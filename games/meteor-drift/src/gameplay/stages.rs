use crate::gameplay::GameState;
use crate::gameplay::entities::{Meteor, MeteorSize};
use crate::gameplay::physics::{Q16_ONE, cosine, mul_q16, sine, wrapped_distance_squared};
use crate::gameplay::tuning::{
    ARENA_RADIUS_MINIMUM, ARENA_RADIUS_START, ARENA_SHRINK_RATE, ARENA_WAVE_RECOVERY_RADIUS,
    COREFRONT_ANCHOR_SPEED_MAX, COREFRONT_ANCHOR_SPEED_MIN, COREFRONT_INTERVAL_WAVES, FIRST_WAVE,
    GRAVITY_BURST_CHARGE_CAP, LARGE_METEOR_SPEED_MAX, LARGE_METEOR_SPEED_MIN,
    MEDIUM_METEOR_SPEED_MAX, MEDIUM_METEOR_SPEED_MIN, METEOR_SPEED_SCALE_BASE_PERCENT,
    METEOR_SPEED_SCALE_MAX_BONUS_PERCENT, METEOR_SPEED_SCALE_PER_WAVE_PERCENT,
    OPENING_METEORS_LATER_WAVES, OPENING_METEORS_WAVE_ONE, OPENING_METEORS_WAVE_THREE,
    OPENING_METEORS_WAVE_TWO, SMALL_METEOR_SPEED_MAX, SMALL_METEOR_SPEED_MIN, SPIN_VARIANCE_MAX,
    SPIN_VARIANCE_MIN,
};

const SPAWN_MIN_DISTANCE: i32 = (5 * Q16_ONE) / 2;
const SPAWN_REJECT_DISTANCE: i32 = 7 * Q16_ONE;
const SPAWN_MAX_DISTANCE: i32 = 17 * Q16_ONE;
const SPAWN_RETRIES: usize = 16;
const TWO_PI_TURN: u32 = 65_536;

pub fn opening_meteors(wave: u16) -> usize {
    match wave {
        0 | FIRST_WAVE => OPENING_METEORS_WAVE_ONE,
        2 => OPENING_METEORS_WAVE_TWO,
        3 => OPENING_METEORS_WAVE_THREE,
        _ => OPENING_METEORS_LATER_WAVES,
    }
}

pub fn is_corefront(wave: u16) -> bool {
    wave >= FIRST_WAVE && wave.is_multiple_of(COREFRONT_INTERVAL_WAVES)
}

pub(crate) fn seed_wave(state: &mut GameState) {
    for meteor in &mut state.entities.meteors {
        meteor.active = false;
    }
    let count = opening_meteors(state.wave);
    for index in 0..count {
        spawn_meteor(state, MeteorSize::Large, false, false, index as u32);
    }
    if is_corefront(state.wave) {
        spawn_meteor(state, MeteorSize::Large, true, true, count as u32);
    }
    state.arena.wave_tick = 0;
    state.arena.warned = false;
    state.arena.shrink_rate = ARENA_SHRINK_RATE;
}

pub(crate) fn start_next_wave(state: &mut GameState) {
    state.wave = state.wave.saturating_add(1).max(1);
    state.arena.radius = (state.arena.radius + ARENA_WAVE_RECOVERY_RADIUS)
        .clamp(ARENA_RADIUS_MINIMUM, ARENA_RADIUS_START);
    state.combat.burst_charge = state.combat.burst_charge.min(GRAVITY_BURST_CHARGE_CAP);
    state.skiff.buffered_fire = 0;
    state.skiff.buffered_burst = 0;
    seed_wave(state);
}

fn spawn_meteor(
    state: &mut GameState,
    size: MeteorSize,
    has_core: bool,
    anchor: bool,
    ordinal: u32,
) {
    let mut best = (0_i32, 0_i32, -1_i128);
    let mut position = None;
    for _ in 0..SPAWN_RETRIES {
        let angle = state.random_u32() as u16;
        let distance =
            state.random_range(SPAWN_MIN_DISTANCE as u32, SPAWN_MAX_DISTANCE as u32) as i32;
        let x = mul_q16(distance, cosine(angle));
        let y = mul_q16(distance, sine(angle));
        let gap = wrapped_distance_squared(x, y, state.skiff.x, state.skiff.y);
        if gap > best.2 {
            best = (x, y, gap);
        }
        if gap >= i128::from(SPAWN_REJECT_DISTANCE).pow(2) {
            position = Some((x, y));
            break;
        }
    }
    let (x, y) = position.unwrap_or((best.0, best.1));
    let angle = state.random_u32() as u16;
    let scale = METEOR_SPEED_SCALE_BASE_PERCENT
        + (u32::from(state.wave.saturating_sub(FIRST_WAVE)) * METEOR_SPEED_SCALE_PER_WAVE_PERCENT)
            .min(METEOR_SPEED_SCALE_MAX_BONUS_PERCENT);
    let (minimum, maximum) = if anchor {
        (COREFRONT_ANCHOR_SPEED_MIN, COREFRONT_ANCHOR_SPEED_MAX)
    } else {
        match size {
            MeteorSize::Large => (LARGE_METEOR_SPEED_MIN, LARGE_METEOR_SPEED_MAX),
            MeteorSize::Medium => (MEDIUM_METEOR_SPEED_MIN, MEDIUM_METEOR_SPEED_MAX),
            MeteorSize::Small => (SMALL_METEOR_SPEED_MIN, SMALL_METEOR_SPEED_MAX),
        }
    };
    let speed = (state.random_range(minimum, maximum) * scale / 100) as i32;
    let speed_angle = (angle as u32 + ordinal * (TWO_PI_TURN / 7)) as u16;
    let spin = (state.random_range(SPIN_VARIANCE_MIN, SPIN_VARIANCE_MAX) as i16)
        * if state.random_u32() & 1 == 0 { 1 } else { -1 };
    let id = state.allocate_id();
    let vx = mul_q16(speed, cosine(speed_angle));
    let vy = mul_q16(speed, sine(speed_angle));
    let slot = state
        .entities
        .meteors
        .iter()
        .position(|meteor| !meteor.active);
    let Some(slot) = slot else {
        return;
    };
    let meteor = &mut state.entities.meteors[slot];
    *meteor = Meteor {
        active: true,
        size,
        has_core,
        anchor,
        id,
        x,
        y,
        vx,
        vy,
        heading: angle,
        spin,
        integrity: 1,
        age: 0,
    };
}
