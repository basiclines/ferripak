use crate::gameplay::combat::{BEAM_HALF_WIDTH_Q8, BEAM_WIDTH_Q8};
use crate::gameplay::entities::Projectile;
use crate::gameplay::physics::{
    FRIENDLY_BOLT_SPEED_Q8, PLAYER_ACCELERATION_Q16, PLAYER_MAX_SPEED_Q16, RAIL_LIMIT_Q8,
    formation_speed_q16, interceptor_x_q8,
};
use crate::gameplay::rules::{self, INTERCEPTOR_Z_Q8, InputFrame};
use crate::gameplay::stages::QA_BOT_SEED;
use crate::gameplay::state::{ENEMY_CAPACITY, GameSnapshot, GameState, MAX_BEAM_CHARGE, Polarity};

const THREAT_WINDOW_TICKS: i32 = 42;
const BOT_BEAM_LANE_CHARGE_THRESHOLD: u8 = 72;
const BOT_BEAM_MIN_TARGETS: usize = 3;
const BOT_PHASE_CYCLE_TICKS: u32 = 180;
const BOT_PHASE_CYCLE_FIRST_TICK: u32 = 1;
const BOT_MOVEMENT_VELOCITY_GAIN: i32 = 32;
const BOT_DEPTH_PRIORITY_DIVISOR: i32 = 8;
const THREAT_LOOKAHEAD_TICKS: i32 = 2 * THREAT_WINDOW_TICKS;
pub const ATTRACT_LOOP_TICKS: u16 = 30 * 60;
pub const ATTRACT_SEED: u32 = QA_BOT_SEED;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QaBot {
    pub seed: u32,
    pub tick: u32,
}

impl Default for QaBot {
    fn default() -> Self {
        Self::new(QA_BOT_SEED)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttractDemo {
    snapshot: GameSnapshot,
    bot: QaBot,
    elapsed_ticks: u16,
}

impl Default for AttractDemo {
    fn default() -> Self {
        Self::new()
    }
}

impl AttractDemo {
    pub fn new() -> Self {
        let mut demo = Self {
            snapshot: GameSnapshot::new_run(0),
            bot: QaBot::new(ATTRACT_SEED),
            elapsed_ticks: 0,
        };
        demo.snapshot.recording = false;
        demo
    }

    pub fn snapshot(&self) -> &GameSnapshot {
        &self.snapshot
    }

    pub const fn elapsed_ticks(&self) -> u16 {
        self.elapsed_ticks
    }

    pub fn presentation_snapshot(&self) -> GameSnapshot {
        let mut snapshot = self.snapshot;
        snapshot.state = GameState::Title;
        snapshot
    }

    pub fn advance(&mut self) -> crate::gameplay::GameEvents {
        let input = self.bot.next_input(&self.snapshot);
        let mut events = rules::advance(&mut self.snapshot, input);
        self.elapsed_ticks += 1;
        if self.snapshot.state == GameState::GameOver {
            events.clear();
            self.restart_simulation();
        }
        if self.elapsed_ticks == ATTRACT_LOOP_TICKS {
            self.reset();
        }
        events
    }

    pub fn reset(&mut self) {
        self.elapsed_ticks = 0;
        self.restart_simulation();
    }

    fn restart_simulation(&mut self) {
        self.snapshot = GameSnapshot::new_run(0);
        self.snapshot.recording = false;
        self.bot = QaBot::new(ATTRACT_SEED);
    }
}

impl QaBot {
    pub const fn new(seed: u32) -> Self {
        Self {
            seed: if seed == 0 { QA_BOT_SEED } else { seed },
            tick: 0,
        }
    }

    pub fn next_input(&mut self, snapshot: &GameSnapshot) -> InputFrame {
        self.tick = self.tick.wrapping_add(1);
        self.advance_seed();
        if matches!(snapshot.state, GameState::Title | GameState::GameOver) {
            return InputFrame {
                start: true,
                confirm: true,
                fire: true,
                ..InputFrame::default()
            };
        }
        if snapshot.state == GameState::Paused {
            return InputFrame {
                start: true,
                ..InputFrame::default()
            };
        }
        if snapshot.state == GameState::StageClear {
            return InputFrame {
                confirm: true,
                ..InputFrame::default()
            };
        }

        let current_x = i32::from(interceptor_x_q8(snapshot));
        let threat = nearest_threat(&snapshot.entities.enemy_bolts, current_x);
        let critical_threat = threat.filter(|(_, eta)| *eta <= THREAT_WINDOW_TICKS);
        let target_x = critical_threat
            .map(|(bolt, eta)| projected_bolt_x(bolt, eta))
            .or_else(|| {
                (snapshot.player.beam_charge >= BOT_BEAM_LANE_CHARGE_THRESHOLD)
                    .then(|| best_beam_lane(snapshot, current_x))
                    .flatten()
            })
            .or_else(|| nearest_enemy_x(snapshot, current_x));
        let phase_input = threat
            .filter(|(_, eta)| *eta <= THREAT_WINDOW_TICKS)
            .and_then(|(bolt, _)| phase_command(snapshot.player.polarity, bolt.polarity))
            .or_else(|| {
                (self.tick % BOT_PHASE_CYCLE_TICKS == BOT_PHASE_CYCLE_FIRST_TICK
                    && snapshot.player.phase_cooldown == 0)
                    .then_some((snapshot.player.polarity.opposite(), true))
            });
        let move_x = target_x.map_or(0, |target| movement_command(snapshot, target, current_x));
        InputFrame {
            move_x,
            fire: true,
            phase_toggle: phase_input.is_some_and(|(_, toggle)| toggle),
            select_void: phase_input
                .is_some_and(|(polarity, toggle)| !toggle && polarity == Polarity::Void),
            select_solar: phase_input
                .is_some_and(|(polarity, toggle)| !toggle && polarity == Polarity::Solar),
            beam: snapshot.player.beam_charge >= MAX_BEAM_CHARGE
                && aligned_targets(snapshot, current_x) >= BOT_BEAM_MIN_TARGETS,
            ..InputFrame::default()
        }
    }

    fn advance_seed(&mut self) {
        let mut value = self.seed;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.seed = value;
    }
}

fn nearest_threat(bolts: &[Projectile], current_x: i32) -> Option<(Projectile, i32)> {
    bolts
        .iter()
        .copied()
        .filter(|bolt| bolt.active && bolt.vz_q8 < 0)
        .filter_map(|bolt| {
            let distance = i32::from(bolt.z_q8 - INTERCEPTOR_Z_Q8);
            let speed = i32::from(-bolt.vz_q8);
            let eta = distance / speed.max(1);
            (distance > 0 && eta <= THREAT_LOOKAHEAD_TICKS).then_some((
                bolt,
                eta,
                (projected_bolt_x(bolt, eta) - current_x).abs(),
            ))
        })
        .min_by_key(|(_, eta, miss)| (*eta, *miss))
        .map(|(bolt, eta, _)| (bolt, eta))
}

fn projected_bolt_x(bolt: Projectile, eta: i32) -> i32 {
    (i32::from(bolt.x_q8) + i32::from(bolt.vx_q8) * eta).clamp(-RAIL_LIMIT_Q8, RAIL_LIMIT_Q8)
}

fn nearest_enemy_x(snapshot: &GameSnapshot, current_x: i32) -> Option<i32> {
    let speed_q8 = formation_speed_q16(snapshot) >> 8;
    let direction = if snapshot.formation.formation_left_to_right {
        1
    } else {
        -1
    };
    snapshot
        .entities
        .enemies
        .iter()
        .filter(|enemy| enemy.active)
        .map(|enemy| {
            let friendly_bolt_speed = i32::from(FRIENDLY_BOLT_SPEED_Q8);
            let flight_ticks = (i32::from(enemy.z_q8) - i32::from(INTERCEPTOR_Z_Q8))
                .max(0)
                .saturating_add(friendly_bolt_speed - 1)
                / friendly_bolt_speed;
            let predicted_x = if enemy.diving {
                i32::from(enemy.x_q8)
            } else {
                let projected = i32::from(enemy.x_q8) + speed_q8 * direction * flight_ticks;
                if (-7 * 256..=7 * 256).contains(&projected) {
                    projected
                } else {
                    i32::from(enemy.x_q8)
                }
            };
            (enemy, predicted_x)
        })
        .min_by_key(|(enemy, predicted_x)| {
            (*predicted_x - current_x).abs()
                + i32::from(enemy.z_q8).abs() / BOT_DEPTH_PRIORITY_DIVISOR
        })
        .map(|(_, predicted_x)| predicted_x)
}

fn movement_command(snapshot: &GameSnapshot, target_x: i32, current_x: i32) -> i8 {
    let error = target_x - current_x;
    let desired_velocity =
        (error * BOT_MOVEMENT_VELOCITY_GAIN).clamp(-PLAYER_MAX_SPEED_Q16, PLAYER_MAX_SPEED_Q16);
    let velocity_error = desired_velocity - snapshot.player.interceptor_velocity_q16;
    (velocity_error * 127 / PLAYER_ACCELERATION_Q16).clamp(-127, 127) as i8
}

fn phase_command(current: Polarity, incoming: Polarity) -> Option<(Polarity, bool)> {
    (current != incoming).then_some((incoming, false))
}

fn aligned_targets(snapshot: &GameSnapshot, current_x: i32) -> usize {
    snapshot
        .entities
        .enemies
        .iter()
        .filter(|enemy| {
            enemy.active && (i32::from(enemy.x_q8) - current_x).abs() <= BEAM_HALF_WIDTH_Q8
        })
        .count()
}

fn best_beam_lane(snapshot: &GameSnapshot, current_x: i32) -> Option<i32> {
    let mut positions = [0; ENEMY_CAPACITY];
    let mut position_count = 0;
    for enemy in snapshot
        .entities
        .enemies
        .iter()
        .filter(|enemy| enemy.active)
    {
        positions[position_count] = i32::from(enemy.x_q8);
        position_count += 1;
    }
    positions[..position_count].sort_unstable();
    let mut best: Option<(i32, usize)> = None;
    let mut end = 0usize;
    for start in 0..position_count {
        end = end.max(start);
        while end < position_count && positions[end] - positions[start] <= BEAM_WIDTH_Q8 {
            end += 1;
        }
        let count = end - start;
        let center = (positions[start] + positions[end - 1]) / 2;
        if count >= 3
            && best.is_none_or(|(best_center, best_count)| {
                count > best_count
                    || (count == best_count
                        && (center - current_x).abs() < (best_center - current_x).abs())
            })
        {
            best = Some((center, count));
        }
    }
    best.map(|(center, _)| center)
}
