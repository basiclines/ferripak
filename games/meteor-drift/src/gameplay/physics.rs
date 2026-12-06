use crate::gameplay::state::{CORE_CAPACITY, METEOR_CAPACITY, SHOT_CAPACITY};
use crate::gameplay::{GameState, InputFrame, Skiff};

pub const Q16_ONE: i32 = 1 << 16;
pub const WORLD_HALF_EXTENT: i32 = 24 * Q16_ONE;
pub const SHIP_TURN_PER_TICK: u16 = 546;
pub const SHIP_THRUST: i32 = 209;
pub const SHIP_SPEED_LIMIT: i32 = 13_107;
pub const SHOT_SPEED: i32 = 15_729;
pub const SHOT_LIFETIME: u16 = 78;
pub const CORE_LIFETIME: u16 = 240;
pub const BRAKE_VELOCITY_SCALE_NUMERATOR: i32 = 94;
pub const BRAKE_VELOCITY_SCALE_DENOMINATOR: i32 = 100;
pub const COAST_DRAG_NUMERATOR: i32 = 9_995;
pub const COAST_DRAG_DENOMINATOR: i32 = 10_000;
pub const CORE_LENS_ACCELERATION: i32 = 79;
pub const BURST_CORE_LENS_ACCELERATION: i32 = 197;
pub const CORE_LENS_FORCE_CAP: u32 = 157;
pub const BURST_CORE_LENS_FORCE_CAP: u32 = 197;

pub fn apply_controls(skiff: &mut Skiff, input: InputFrame) {
    let turn = input.turn.clamp(-1, 1);
    skiff.heading = skiff
        .heading
        .wrapping_add((turn as i16 * SHIP_TURN_PER_TICK as i16) as u16);
    if input.thrust {
        skiff.vx = skiff
            .vx
            .saturating_add(mul_q16(SHIP_THRUST, cosine(skiff.heading)));
        skiff.vy = skiff
            .vy
            .saturating_add(mul_q16(SHIP_THRUST, sine(skiff.heading)));
    }
    let (numerator, denominator) = if input.brake {
        (
            BRAKE_VELOCITY_SCALE_NUMERATOR,
            BRAKE_VELOCITY_SCALE_DENOMINATOR,
        )
    } else {
        (COAST_DRAG_NUMERATOR, COAST_DRAG_DENOMINATOR)
    };
    skiff.vx = skiff.vx.saturating_mul(numerator) / denominator;
    skiff.vy = skiff.vy.saturating_mul(numerator) / denominator;
    cap_velocity(&mut skiff.vx, &mut skiff.vy, SHIP_SPEED_LIMIT);
    skiff.x = wrap_world(skiff.x.saturating_add(skiff.vx));
    skiff.y = wrap_world(skiff.y.saturating_add(skiff.vy));
}

pub fn move_entities(state: &mut GameState) {
    let (meteor_indices, meteor_count) = ordered_meteor_indices(state);
    for meteor in meteor_indices[..meteor_count].iter().copied() {
        let entity = &mut state.entities.meteors[meteor];
        entity.x = wrap_world(entity.x.saturating_add(entity.vx));
        entity.y = wrap_world(entity.y.saturating_add(entity.vy));
        entity.heading = entity.heading.wrapping_add(entity.spin as u16);
        entity.age = entity.age.saturating_add(1);
    }
    let (shot_indices, shot_count) = ordered_shot_indices(state);
    for shot_index in shot_indices[..shot_count].iter().copied() {
        bend_shot(state, shot_index);
        let shot = &mut state.entities.shots[shot_index];
        shot.x = wrap_world(shot.x.saturating_add(shot.vx));
        shot.y = wrap_world(shot.y.saturating_add(shot.vy));
        shot.age = shot.age.saturating_add(1);
        if shot.age >= SHOT_LIFETIME {
            shot.active = false;
        }
    }
    for core in state.entities.cores.iter_mut().filter(|core| core.active) {
        core.age = core.age.saturating_add(1);
        if core.age >= core.lifetime {
            core.active = false;
        }
    }
}

pub fn distance_squared(ax: i32, ay: i32, bx: i32, by: i32) -> i128 {
    let dx = i128::from(ax) - i128::from(bx);
    let dy = i128::from(ay) - i128::from(by);
    dx * dx + dy * dy
}

pub fn wrapped_distance_squared(ax: i32, ay: i32, bx: i32, by: i32) -> i128 {
    let dx = i128::from(shortest_wrapped_delta(ax, bx));
    let dy = i128::from(shortest_wrapped_delta(ay, by));
    dx * dx + dy * dy
}

pub fn shortest_wrapped_delta(from: i32, to: i32) -> i32 {
    let half_extent = i64::from(WORLD_HALF_EXTENT);
    let world_width = half_extent * 2;
    (i64::from(to) - i64::from(from) + half_extent).rem_euclid(world_width) as i32
        - WORLD_HALF_EXTENT
}

pub fn wrap_world(value: i32) -> i32 {
    let half_extent = i64::from(WORLD_HALF_EXTENT);
    ((i64::from(value) + half_extent).rem_euclid(2 * half_extent) - half_extent) as i32
}

pub fn sine(turn: u16) -> i32 {
    let signed = if turn >= 32_768 {
        i32::from(turn) - 65_536
    } else {
        i32::from(turn)
    };
    let product = 16_i64 * i64::from(signed) * i64::from(32_768 - signed.abs()) / 65_536;
    let correction = product * (product.abs() - 65_536) * 14_746 / (65_536_i64 * 65_536);
    (product + correction).clamp(-65_536, 65_536) as i32
}

pub fn cosine(turn: u16) -> i32 {
    sine(turn.wrapping_add(16_384))
}

pub fn mul_q16(left: i32, right: i32) -> i32 {
    ((i64::from(left) * i64::from(right)) >> 16) as i32
}

fn bend_shot(state: &mut GameState, shot_index: usize) {
    let shot = state.entities.shots[shot_index];
    if !shot.active {
        return;
    }
    let before = magnitude(shot.vx, shot.vy);
    let mut fx = 0_i64;
    let mut fy = 0_i64;
    let (core_indices, core_count) = ordered_core_indices(state);
    for core in core_indices[..core_count].iter().copied() {
        let lens = state.entities.cores[core];
        let dx = i64::from(shortest_wrapped_delta(shot.x, lens.x));
        let dy = i64::from(shortest_wrapped_delta(shot.y, lens.y));
        let distance = integer_sqrt((dx * dx + dy * dy) as u64) as i64;
        if distance == 0 || distance >= i64::from(lens.radius) {
            continue;
        }
        let strength = if lens.burst {
            BURST_CORE_LENS_ACCELERATION
        } else {
            CORE_LENS_ACCELERATION
        };
        let falloff = i64::from(lens.radius) - distance;
        let acceleration = i64::from(strength) * falloff / i64::from(lens.radius);
        fx += dx * acceleration / distance;
        fy += dy * acceleration / distance;
    }
    let force = magnitude(fx as i32, fy as i32);
    let limit = if state
        .entities
        .cores
        .iter()
        .any(|core| core.active && core.burst)
    {
        BURST_CORE_LENS_FORCE_CAP
    } else {
        CORE_LENS_FORCE_CAP
    };
    if force > limit {
        fx = fx * i64::from(limit) / i64::from(force);
        fy = fy * i64::from(limit) / i64::from(force);
    }
    let target = &mut state.entities.shots[shot_index];
    if fx != 0 || fy != 0 {
        target.bent = true;
        target.vx = target.vx.saturating_add(fx as i32);
        target.vy = target.vy.saturating_add(fy as i32);
        let after = magnitude(target.vx, target.vy);
        let cap = before.saturating_mul(5) / 4;
        if after > cap && after > 0 {
            target.vx = (i64::from(target.vx) * i64::from(cap) / i64::from(after)) as i32;
            target.vy = (i64::from(target.vy) * i64::from(cap) / i64::from(after)) as i32;
        }
    }
}

fn ordered_meteor_indices(state: &GameState) -> ([usize; METEOR_CAPACITY], usize) {
    let mut indices = [0; METEOR_CAPACITY];
    let mut count = 0;
    for (index, item) in state.entities.meteors.iter().enumerate() {
        if item.active {
            indices[count] = index;
            count += 1;
        }
    }
    indices[..count].sort_unstable_by_key(|&index| state.entities.meteors[index].id);
    (indices, count)
}

fn ordered_shot_indices(state: &GameState) -> ([usize; SHOT_CAPACITY], usize) {
    let mut indices = [0; SHOT_CAPACITY];
    let mut count = 0;
    for (index, item) in state.entities.shots.iter().enumerate() {
        if item.active {
            indices[count] = index;
            count += 1;
        }
    }
    indices[..count].sort_unstable_by_key(|&index| state.entities.shots[index].id);
    (indices, count)
}

fn ordered_core_indices(state: &GameState) -> ([usize; CORE_CAPACITY], usize) {
    let mut indices = [0; CORE_CAPACITY];
    let mut count = 0;
    for (index, item) in state.entities.cores.iter().enumerate() {
        if item.active {
            indices[count] = index;
            count += 1;
        }
    }
    indices[..count].sort_unstable_by_key(|&index| state.entities.cores[index].id);
    (indices, count)
}

fn cap_velocity(vx: &mut i32, vy: &mut i32, cap: i32) {
    let speed = magnitude(*vx, *vy);
    if speed > cap as u32 && speed != 0 {
        *vx = (i64::from(*vx) * i64::from(cap) / i64::from(speed)) as i32;
        *vy = (i64::from(*vy) * i64::from(cap) / i64::from(speed)) as i32;
    }
}

fn magnitude(x: i32, y: i32) -> u32 {
    let x = u64::from(x.unsigned_abs());
    let y = u64::from(y.unsigned_abs());
    integer_sqrt(x * x + y * y) as u32
}

fn integer_sqrt(value: u64) -> u64 {
    if value < 2 {
        return value;
    }
    let mut x = value;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}
