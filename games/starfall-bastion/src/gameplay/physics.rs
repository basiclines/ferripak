use crate::gameplay::entities::EnemyKind;
use crate::gameplay::stages::{
    DIVE_INTERVAL_TICKS, DIVE_TRAVEL_TICKS, DIVE_WARNING_TICKS, FORMATION_INITIAL_SPEED_Q16,
    FORMATION_KILL_SPEED_Q16, FORMATION_MAX_SPEED_Q16, FORMATION_WAVE_SPEED_Q16, next_random,
};
use crate::gameplay::state::GameSnapshot;

pub const Q8_ONE: i32 = 1 << 8;
pub const Q16_ONE: i32 = 1 << 16;
pub const RAIL_LIMIT_Q16: i32 = 7 * Q16_ONE;
pub const RAIL_LIMIT_Q8: i32 = 7 * Q8_ONE;
pub(crate) const RAIL_LIMIT_Q8_I16: i16 = RAIL_LIMIT_Q8 as i16;
pub const ARENA_Z_MIN_Q8: i16 = -12 * Q8_ONE as i16;
pub const ARENA_Z_MAX_Q8: i16 = 18 * Q8_ONE as i16;
pub const PLAYER_ACCELERATION_Q16: i32 = 2_949;
pub const PLAYER_MAX_SPEED_Q16: i32 = 20_972;
pub const PLAYER_BRAKING_MAX_SPEED_Q16: i32 = 7_209;
pub const PLAYER_NEUTRAL_DRAG_Q8: i32 = 210;
pub const FRIENDLY_BOLT_SPEED_Q8: i16 = 108;
pub const ENEMY_BOLT_SPEED_Q8: i16 = 33;
const DIVE_X_AMPLITUDE_Q8: i32 = 614;
const DIVE_Z_AMPLITUDE_Q8: i32 = 6_144;
const FORMATION_EDGE_DROP_Q8: i16 = 90;

pub fn clamp_interceptor_x(x_q16: i32) -> i32 {
    x_q16.clamp(-RAIL_LIMIT_Q16, RAIL_LIMIT_Q16)
}

pub fn advance_interceptor(snapshot: &mut GameSnapshot, move_x: i8) {
    let command = i32::from(move_x.clamp(-127, 127));
    if command == 0 {
        snapshot.player.interceptor_velocity_q16 =
            snapshot.player.interceptor_velocity_q16 * PLAYER_NEUTRAL_DRAG_Q8 / 256;
    } else {
        let velocity =
            snapshot.player.interceptor_velocity_q16 + PLAYER_ACCELERATION_Q16 * command / 127;
        let speed_limit = if velocity != 0 && command.signum() != velocity.signum() {
            PLAYER_BRAKING_MAX_SPEED_Q16
        } else {
            PLAYER_MAX_SPEED_Q16
        };
        snapshot.player.interceptor_velocity_q16 = velocity.clamp(-speed_limit, speed_limit);
    }

    snapshot.player.interceptor_x_q16 = clamp_interceptor_x(
        snapshot.player.interceptor_x_q16 + snapshot.player.interceptor_velocity_q16,
    );
    if snapshot.player.interceptor_x_q16.abs() == RAIL_LIMIT_Q16 {
        snapshot.player.interceptor_velocity_q16 = 0;
    }
}

pub fn formation_speed_q16(snapshot: &GameSnapshot) -> i32 {
    let initial_count = i32::from(
        crate::gameplay::stages::definition(snapshot.progression.stage, snapshot.progression.wave)
            .enemy_count,
    );
    let destroyed = initial_count.saturating_sub(snapshot.active_enemy_count() as i32);
    let cleared_waves = i32::from(snapshot.progression.stage.saturating_sub(1))
        * i32::from(crate::gameplay::stages::LEADER_WAVE)
        + i32::from(snapshot.progression.wave.saturating_sub(1));
    (FORMATION_INITIAL_SPEED_Q16
        + destroyed * FORMATION_KILL_SPEED_Q16
        + cleared_waves * FORMATION_WAVE_SPEED_Q16)
        .min(FORMATION_MAX_SPEED_Q16)
}

pub fn advance_enemies(snapshot: &mut GameSnapshot) -> Option<usize> {
    let speed_q8 = (formation_speed_q16(snapshot) >> 8).max(1);
    let direction = if snapshot.formation.formation_left_to_right {
        1
    } else {
        -1
    };
    for enemy in snapshot
        .entities
        .enemies
        .iter_mut()
        .filter(|enemy| enemy.active && !enemy.diving)
    {
        enemy.x_q8 = clamp_q8_x(i32::from(enemy.x_q8) + speed_q8 * direction);
    }
    if snapshot.entities.enemies.iter().any(|enemy| {
        enemy.active
            && !enemy.diving
            && (enemy.x_q8 >= 7 * Q8_ONE as i16 || enemy.x_q8 <= -7 * Q8_ONE as i16)
    }) {
        snapshot.formation.formation_left_to_right = !snapshot.formation.formation_left_to_right;
        for enemy in snapshot
            .entities
            .enemies
            .iter_mut()
            .filter(|enemy| enemy.active)
        {
            enemy.z_q8 = enemy.z_q8.saturating_add(FORMATION_EDGE_DROP_Q8);
        }
    }

    let telegraph_index = schedule_diver(snapshot);
    advance_divers(snapshot);
    telegraph_index
}

fn schedule_diver(snapshot: &mut GameSnapshot) -> Option<usize> {
    if snapshot.active_enemy_count() == 0
        || snapshot.tick % DIVE_INTERVAL_TICKS != 0
        || snapshot
            .entities
            .enemies
            .iter()
            .any(|enemy| enemy.active && enemy.diving)
    {
        return None;
    }
    let start = (next_random(snapshot) as usize) % snapshot.entities.enemies.len();
    for offset in 0..snapshot.entities.enemies.len() {
        let index = (start + offset) % snapshot.entities.enemies.len();
        let enemy = &mut snapshot.entities.enemies[index];
        if enemy.active && enemy.kind != EnemyKind::Leader {
            enemy.diving = true;
            enemy.action_timer = DIVE_WARNING_TICKS + DIVE_TRAVEL_TICKS;
            enemy.vx_q8 = 0;
            return Some(index);
        }
    }
    None
}

fn advance_divers(snapshot: &mut GameSnapshot) {
    for enemy in snapshot
        .entities
        .enemies
        .iter_mut()
        .filter(|enemy| enemy.active && enemy.diving)
    {
        let previous_timer = enemy.action_timer;
        enemy.action_timer = enemy.action_timer.saturating_sub(1);
        if previous_timer <= DIVE_TRAVEL_TICKS {
            let t = DIVE_TRAVEL_TICKS - enemy.action_timer;
            let previous_t = t.saturating_sub(1);
            let x_now = dive_sine(t.saturating_mul(4)) * DIVE_X_AMPLITUDE_Q8 / 256;
            let x_before = dive_sine(previous_t.saturating_mul(4)) * DIVE_X_AMPLITUDE_Q8 / 256;
            let z_now = dive_sine(t.saturating_mul(2)) * DIVE_Z_AMPLITUDE_Q8 / 256;
            let z_before = dive_sine(previous_t.saturating_mul(2)) * DIVE_Z_AMPLITUDE_Q8 / 256;
            enemy.x_q8 = clamp_q8_x(i32::from(enemy.x_q8) + x_now - x_before);
            enemy.z_q8 = (i32::from(enemy.z_q8) - (z_now - z_before))
                .clamp(i32::from(ARENA_Z_MIN_Q8), i32::from(ARENA_Z_MAX_Q8))
                as i16;
        }
        if enemy.action_timer == 0 {
            enemy.diving = false;
        }
    }
}

fn dive_sine(degrees: u16) -> i32 {
    let phase = i32::from(degrees % 360);
    let (position, sign) = if phase <= 180 {
        (phase, 1)
    } else {
        (360 - phase, -1)
    };
    sign * (4 * position * (180 - position) * 256 / (180 * 180))
}

pub fn clamp_q8_x(value: i32) -> i16 {
    value.clamp(-RAIL_LIMIT_Q8, RAIL_LIMIT_Q8) as i16
}

pub fn interceptor_x_q8(snapshot: &GameSnapshot) -> i16 {
    (snapshot.player.interceptor_x_q16 / 256).clamp(-RAIL_LIMIT_Q8, RAIL_LIMIT_Q8) as i16
}
