use crate::gameplay::entities::{GravityCore, Meteor, MeteorSize, Shot};
use crate::gameplay::input::BURST_BUTTON;
use crate::gameplay::physics::{
    CORE_LIFETIME, Q16_ONE, SHOT_SPEED, apply_controls, cosine, mul_q16, sine,
    wrapped_distance_squared,
};
use crate::gameplay::state::{METEOR_CAPACITY, SHOT_CAPACITY};
use crate::gameplay::tuning::{
    BENT_HIT_SCORE_BONUS, BURST_BUFFER_TICKS, BURST_CHARGE_PER_LENSED_HIT, COMBO_MULTIPLIER_CAP,
    COMBO_WINDOW_TICKS, FIRE_BUFFER_TICKS, FIRE_INTERVAL_TICKS, FRAGMENT_HEADING_MAX,
    FRAGMENT_HEADING_MIN, FRAGMENT_SPIN_CENTER, GRAVITY_BURST_CHARGE_CAP,
    GRAVITY_BURST_CHARGE_REQUIRED, GRAVITY_BURST_LIFETIME_TICKS, GRAVITY_BURST_RADIUS,
    GRAVITY_CORE_RADIUS, MEDIUM_FRAGMENT_SPEED, SMALL_FRAGMENT_SPEED, SPIN_VARIANCE_MAX,
    SPIN_VARIANCE_MIN, TINY_FRAGMENT_SPEED,
};
use crate::gameplay::{GameEvent, GameState, InputFrame};

pub(crate) fn update_player(
    state: &mut GameState,
    input: InputFrame,
    rising: u16,
    events: &mut Vec<GameEvent>,
) {
    apply_controls(&mut state.skiff, input);
    if input.thrust {
        events.push(GameEvent::Thrust);
    }
    if input.fire {
        state.skiff.buffered_fire = FIRE_BUFFER_TICKS;
    }
    if (input.fire || state.skiff.buffered_fire > 0)
        && state.combat.fire_cooldown == 0
        && state.entities.active_shot_count() < 4
    {
        spawn_shot(state);
        state.combat.fire_cooldown = FIRE_INTERVAL_TICKS;
        state.skiff.buffered_fire = 0;
        events.push(GameEvent::PulseFired);
    }
    if rising & BURST_BUTTON != 0 && state.combat.burst_charge == GRAVITY_BURST_CHARGE_REQUIRED {
        state.skiff.buffered_burst = BURST_BUFFER_TICKS;
    }
    if state.skiff.buffered_burst > 0 {
        if state.combat.burst_charge != GRAVITY_BURST_CHARGE_REQUIRED {
            state.skiff.buffered_burst = 0;
        } else if state.combat.burst_cooldown == 0 && spawn_burst(state) {
            state.combat.burst_charge = 0;
            state.combat.burst_cooldown = GRAVITY_BURST_LIFETIME_TICKS;
            state.skiff.buffered_burst = 0;
            events.push(GameEvent::GravityBurst);
        }
    }
}

fn spawn_shot(state: &mut GameState) {
    let Some(slot) = state.entities.shots.iter().position(|shot| !shot.active) else {
        return;
    };
    let id = state.allocate_id();
    let direction_x = cosine(state.skiff.heading);
    let direction_y = sine(state.skiff.heading);
    state.entities.shots[slot] = Shot {
        active: true,
        bent: false,
        id,
        x: state.skiff.x,
        y: state.skiff.y,
        vx: state
            .skiff
            .vx
            .saturating_add(mul_q16(SHOT_SPEED, direction_x)),
        vy: state
            .skiff
            .vy
            .saturating_add(mul_q16(SHOT_SPEED, direction_y)),
        age: 0,
    };
}

fn spawn_burst(state: &mut GameState) -> bool {
    let Some(slot) = state.entities.cores.iter().position(|core| !core.active) else {
        return false;
    };
    let id = state.allocate_id();
    state.entities.cores[slot] = GravityCore {
        active: true,
        burst: true,
        id,
        x: state.skiff.x,
        y: state.skiff.y,
        age: 0,
        lifetime: GRAVITY_BURST_LIFETIME_TICKS,
        radius: GRAVITY_BURST_RADIUS,
    };
    true
}

pub(crate) fn resolve_shot_hits(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let mut meteor_order = [(0_u32, 0_usize); METEOR_CAPACITY];
    let mut meteor_count = 0;
    for (index, meteor) in state.entities.meteors.iter().enumerate() {
        if meteor.active {
            meteor_order[meteor_count] = (meteor.id, index);
            meteor_count += 1;
        }
    }
    meteor_order[..meteor_count].sort_unstable_by_key(|&(id, _)| id);

    let mut shot_order = [(0_u32, 0_usize); SHOT_CAPACITY];
    let mut shot_count = 0;
    for (index, shot) in state.entities.shots.iter().enumerate() {
        if shot.active {
            shot_order[shot_count] = (shot.id, index);
            shot_count += 1;
        }
    }
    shot_order[..shot_count].sort_unstable_by_key(|&(id, _)| id);

    for &(shot_id, shot_index) in &shot_order[..shot_count] {
        let shot = state.entities.shots[shot_index];
        if !shot.active || shot.id != shot_id {
            continue;
        }
        for &(meteor_id, meteor_index) in &meteor_order[..meteor_count] {
            let meteor = state.entities.meteors[meteor_index];
            if !meteor.active || meteor.id != meteor_id {
                continue;
            }
            if shot_overlaps_meteor(state, shot_index, meteor_index) {
                state.entities.shots[shot_index].active = false;
                state.entities.meteors[meteor_index].active = false;
                score_hit(state, meteor.size, shot.bent);
                split_meteor(state, meteor, events);
                state.skiff.hit_stop = state.skiff.hit_stop.max(meteor.size.hit_stop());
                events.push(GameEvent::MeteorHit);
                break;
            }
        }
    }
}

fn shot_overlaps_meteor(state: &GameState, shot: usize, meteor: usize) -> bool {
    let shot = state.entities.shots[shot];
    let meteor = state.entities.meteors[meteor];
    let radius = meteor.size.radius() + Q16_ONE / 5;
    wrapped_distance_squared(shot.x, shot.y, meteor.x, meteor.y) <= i128::from(radius).pow(2)
}

fn score_hit(state: &mut GameState, size: MeteorSize, bent: bool) {
    if state.combat.combo_timer == 0 {
        state.combat.combo = 1;
    } else {
        state.combat.combo = (state.combat.combo + 1).min(COMBO_MULTIPLIER_CAP);
    }
    state.combat.combo_timer = COMBO_WINDOW_TICKS;
    let base = size.score() + if bent { BENT_HIT_SCORE_BONUS } else { 0 };
    state.score = state
        .score
        .saturating_add(base.saturating_mul(u32::from(state.combat.combo)));
    if bent {
        state.combat.burst_charge =
            (state.combat.burst_charge + BURST_CHARGE_PER_LENSED_HIT).min(GRAVITY_BURST_CHARGE_CAP);
    }
}

fn split_meteor(state: &mut GameState, meteor: Meteor, events: &mut Vec<GameEvent>) {
    if meteor.size == MeteorSize::Large {
        let core_child = meteor.has_core || meteor.anchor;
        spawn_fragment(state, meteor, MeteorSize::Medium, core_child);
        spawn_fragment(state, meteor, MeteorSize::Medium, false);
    } else if meteor.size == MeteorSize::Medium {
        if meteor.has_core {
            spawn_core(state, meteor.x, meteor.y);
            events.push(GameEvent::CoreReveal);
        }
        spawn_fragment(state, meteor, MeteorSize::Small, false);
        spawn_fragment(state, meteor, MeteorSize::Small, false);
    }
}

fn spawn_fragment(state: &mut GameState, parent: Meteor, size: MeteorSize, has_core: bool) {
    let Some(slot) = state
        .entities
        .meteors
        .iter()
        .position(|meteor| !meteor.active)
    else {
        return;
    };
    let angle = (parent.heading as u32
        + state.random_range(FRAGMENT_HEADING_MIN, FRAGMENT_HEADING_MAX)) as u16;
    let speed = match size {
        MeteorSize::Large => MEDIUM_FRAGMENT_SPEED,
        MeteorSize::Medium => SMALL_FRAGMENT_SPEED,
        MeteorSize::Small => TINY_FRAGMENT_SPEED,
    };
    let id = state.allocate_id();
    state.entities.meteors[slot] = Meteor {
        active: true,
        size,
        has_core,
        anchor: false,
        id,
        x: parent.x,
        y: parent.y,
        vx: parent.vx / 2 + mul_q16(speed, cosine(angle)),
        vy: parent.vy / 2 + mul_q16(speed, sine(angle)),
        heading: angle,
        spin: (state.random_range(SPIN_VARIANCE_MIN, SPIN_VARIANCE_MAX) as i16)
            - FRAGMENT_SPIN_CENTER,
        integrity: 1,
        age: 0,
    };
}

fn spawn_core(state: &mut GameState, x: i32, y: i32) {
    let Some(slot) = state.entities.cores.iter().position(|core| !core.active) else {
        return;
    };
    let id = state.allocate_id();
    state.entities.cores[slot] = GravityCore {
        active: true,
        burst: false,
        id,
        x,
        y,
        age: 0,
        lifetime: CORE_LIFETIME,
        radius: GRAVITY_CORE_RADIUS,
    };
}
