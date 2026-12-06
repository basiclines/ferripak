use crate::gameplay::entities::Meteor;
use crate::gameplay::physics::{
    Q16_ONE, cosine, distance_squared, shortest_wrapped_delta, sine, wrapped_distance_squared,
};
use crate::gameplay::tuning::GRAVITY_BURST_CHARGE_REQUIRED;
use crate::gameplay::{GameState, InputFrame};

const AIM_STEPS: u32 = 256;
const AIM_TOLERANCE: i32 = 1_638;
const FIRE_WINDOW_TICKS: u64 = 7;
const BOUNDARY_APPROACH_TICKS: u64 = 101;
const RETREAT_RADIUS: i32 = 8 * Q16_ONE;

pub fn input_for_tick(seed: u32, tick: u64) -> InputFrame {
    let mut value = seed ^ tick as u32 ^ (tick >> 32) as u32;
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    let phase = (tick / 48) % 8;
    InputFrame {
        turn: match (value >> 4) & 3 {
            0 => -1,
            1 => 1,
            _ => 0,
        },
        thrust: phase == 0 || phase == 1 || value & 1 != 0,
        brake: phase == 4 || phase == 5 || value & 2 != 0,
        fire: !tick.is_multiple_of(FIRE_WINDOW_TICKS) || value & 7 == 0,
        gravity_burst: tick.is_multiple_of(31) || value & 31 == 0,
        pause: false,
        start: false,
        select: false,
    }
}

pub fn input_for_state(state: &GameState) -> InputFrame {
    if state.tick <= BOUNDARY_APPROACH_TICKS {
        return InputFrame {
            thrust: true,
            fire: true,
            gravity_burst: state.combat.burst_charge >= GRAVITY_BURST_CHARGE_REQUIRED,
            ..InputFrame::default()
        };
    }

    if state.arena.warned
        && distance_squared(state.skiff.x, state.skiff.y, 0, 0) > i128::from(RETREAT_RADIUS).pow(2)
    {
        let desired = heading_to(
            state.skiff.x.saturating_neg(),
            state.skiff.y.saturating_neg(),
        );
        let difference = desired.wrapping_sub(state.skiff.heading) as i16;
        let aligned = difference.unsigned_abs() <= AIM_TOLERANCE as u16;
        return InputFrame {
            turn: if aligned {
                0
            } else if difference < 0 {
                -1
            } else {
                1
            },
            thrust: aligned,
            brake: !aligned,
            gravity_burst: state.combat.burst_charge >= GRAVITY_BURST_CHARGE_REQUIRED,
            ..InputFrame::default()
        };
    }

    let Some(target) = nearest_meteor(state) else {
        let wandering = input_for_tick(state.rng_state, state.tick);
        return InputFrame {
            thrust: false,
            brake: true,
            fire: false,
            gravity_burst: state.combat.burst_charge >= GRAVITY_BURST_CHARGE_REQUIRED,
            ..wandering
        };
    };
    let desired = heading_to(
        shortest_wrapped_delta(state.skiff.x, target.x),
        shortest_wrapped_delta(state.skiff.y, target.y),
    );
    let difference = desired.wrapping_sub(state.skiff.heading) as i16;
    let turn = if difference.unsigned_abs() <= AIM_TOLERANCE as u16 {
        0
    } else if difference < 0 {
        -1
    } else {
        1
    };
    InputFrame {
        turn,
        thrust: false,
        brake: true,
        fire: true,
        gravity_burst: state.combat.burst_charge >= GRAVITY_BURST_CHARGE_REQUIRED,
        pause: false,
        start: false,
        select: false,
    }
}

fn nearest_meteor(state: &GameState) -> Option<Meteor> {
    state
        .entities
        .meteors
        .iter()
        .copied()
        .filter(|meteor| meteor.active)
        .min_by_key(|meteor| {
            (
                wrapped_distance_squared(meteor.x, meteor.y, state.skiff.x, state.skiff.y),
                meteor.id,
            )
        })
}

fn heading_to(dx: i32, dy: i32) -> u16 {
    let mut best_heading = 0;
    let mut best_dot = i128::MIN;
    for step in 0..AIM_STEPS {
        let heading = (step * (65_536 / AIM_STEPS)) as u16;
        let dot = i128::from(dx) * i128::from(cosine(heading))
            + i128::from(dy) * i128::from(sine(heading));
        if dot > best_dot {
            best_dot = dot;
            best_heading = heading;
        }
    }
    best_heading
}
