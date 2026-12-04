use crate::gameplay::entities::{BASE_ENEMY_HIT_POINTS, Enemy, EnemyKind, MAX_ENEMY_HIT_POINTS};
use crate::gameplay::state::{ENEMY_CAPACITY, GameSnapshot};

pub const QA_BOT_SEED: u32 = 0x5346_4233;
pub(crate) const FIRST_STAGE: u8 = 1;
pub(crate) const FIRST_WAVE: u8 = 1;
pub const STANDARD_WAVES_PER_STAGE: u8 = 3;
pub const LEADER_WAVE: u8 = 4;
pub const FORMATION_INITIAL_SPEED_Q16: i32 = 786;
pub const FORMATION_KILL_SPEED_Q16: i32 = 43;
pub const FORMATION_WAVE_SPEED_Q16: i32 = 98;
pub const FORMATION_MAX_SPEED_Q16: i32 = 3_604;
pub const ATTACK_INITIAL_INTERVAL: u32 = 105;
pub const ATTACK_MIN_INTERVAL: u32 = 42;
pub const DIVE_WARNING_TICKS: u16 = 30;
pub const DIVE_TRAVEL_TICKS: u16 = 90;
pub(crate) const MAX_DIVE_TIMER_TICKS: u16 = DIVE_WARNING_TICKS + DIVE_TRAVEL_TICKS;
pub(crate) const DIVE_INTERVAL_TICKS: u32 = 210;

const BASE_BANDS: [u8; 5] = [6, 8, 10, 8, 8];
const EXTRA_BAND_SIZE: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageDefinition {
    pub enemy_count: u8,
    pub wave_count: u8,
}

pub const fn first_stage() -> StageDefinition {
    StageDefinition {
        enemy_count: 40,
        wave_count: LEADER_WAVE,
    }
}

pub fn definition(stage: u8, wave: u8) -> StageDefinition {
    let extra_bands = usize::from(stage.saturating_sub(1)).min(2);
    let regular_count = BASE_BANDS
        .iter()
        .map(|count| usize::from(*count))
        .sum::<usize>()
        + extra_bands * usize::from(EXTRA_BAND_SIZE);
    StageDefinition {
        enemy_count: if wave == LEADER_WAVE {
            3
        } else {
            regular_count.min(ENEMY_CAPACITY) as u8
        },
        wave_count: LEADER_WAVE,
    }
}

pub fn attack_interval(snapshot: &GameSnapshot) -> u32 {
    let cleared_waves = u32::from(snapshot.progression.stage.saturating_sub(1))
        * u32::from(LEADER_WAVE)
        + u32::from(snapshot.progression.wave.saturating_sub(1));
    let destroyed =
        u32::from(definition(snapshot.progression.stage, snapshot.progression.wave).enemy_count)
            .saturating_sub(snapshot.active_enemy_count() as u32);
    ATTACK_INITIAL_INTERVAL
        .saturating_sub(cleared_waves * 2)
        .saturating_sub(destroyed / 5)
        .max(ATTACK_MIN_INTERVAL)
}

pub fn spawn_wave(snapshot: &mut GameSnapshot) {
    snapshot.entities.enemies = [Enemy::default(); ENEMY_CAPACITY];
    snapshot.formation.formation_left_to_right = true;
    let stage = definition(snapshot.progression.stage, snapshot.progression.wave);
    if snapshot.progression.wave == LEADER_WAVE {
        spawn_leader(snapshot);
        return;
    }

    let band_count = usize::from(snapshot.progression.stage.saturating_sub(1)).min(2);
    let mut slot = 0usize;
    for (row, count) in BASE_BANDS
        .iter()
        .copied()
        .chain(std::iter::repeat_n(EXTRA_BAND_SIZE, band_count))
        .enumerate()
    {
        for lane in 0..count {
            if slot >= usize::from(stage.enemy_count) {
                return;
            }
            let offset = if snapshot.progression.wave == FIRST_WAVE
                && snapshot.progression.stage == FIRST_STAGE
            {
                0
            } else {
                (next_random(snapshot) % 3) as i16 - 1
            };
            let centered_lane = i16::from(lane) * 2 - (i16::from(count) - 1);
            let kind = match (slot + row + usize::from(snapshot.progression.stage)) % 9 {
                0..=4 => EnemyKind::Prism,
                5..=6 => EnemyKind::Needle,
                _ => EnemyKind::Bulwark,
            };
            snapshot.entities.enemies[slot] = Enemy {
                active: true,
                kind,
                lane,
                row: row as u8,
                hit_points: if kind == EnemyKind::Bulwark {
                    MAX_ENEMY_HIT_POINTS
                } else {
                    BASE_ENEMY_HIT_POINTS
                },
                x_q8: centered_lane * 141 + offset * 18,
                z_q8: (2 + row as i16 * 2) * 256,
                ..Enemy::default()
            };
            slot += 1;
        }
    }
}

fn spawn_leader(snapshot: &mut GameSnapshot) {
    for cell in 0..3 {
        let lane = [5, 7, 9][cell];
        snapshot.entities.enemies[cell] = Enemy {
            active: true,
            kind: EnemyKind::Leader,
            lane,
            row: 0,
            hit_points: MAX_ENEMY_HIT_POINTS,
            diving: true,
            x_q8: (i16::from(lane) - 7) * 256,
            z_q8: 8 * 256,
            action_timer: MAX_DIVE_TIMER_TICKS,
            ..Enemy::default()
        };
    }
}

pub fn next_random(snapshot: &mut GameSnapshot) -> u32 {
    let mut value = snapshot.formation.rng;
    if value == 0 {
        value = QA_BOT_SEED;
    }
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    snapshot.formation.rng = value;
    value
}
