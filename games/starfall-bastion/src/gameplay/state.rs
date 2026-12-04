use crate::gameplay::entities::{Enemy, Projectile};
use crate::gameplay::stages::{FIRST_STAGE, FIRST_WAVE};

pub const SHIELD_COLUMNS: usize = 7;
pub const SHIELD_ROWS: usize = 5;
pub const SHIELD_CELLS: usize = SHIELD_COLUMNS * SHIELD_ROWS;
pub const MAX_SHIELD_INTEGRITY: u8 = 2;
pub const ENEMY_CAPACITY: usize = 56;
pub const ENEMY_BOLT_CAPACITY: usize = 12;
pub const PLAYER_BOLT_CAPACITY: usize = 3;
pub const MAX_LIVES: u8 = 3;
pub const BASE_COMBO_MULTIPLIER: u8 = 1;
pub const MAX_COMBO_MULTIPLIER: u8 = 5;
pub const COMBO_WINDOW_TICKS: u8 = 90;
pub const MAX_BEAM_CHARGE: u8 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GameState {
    #[default]
    Title,
    Playing,
    StageClear,
    Paused,
    GameOver,
}

impl GameState {
    pub(crate) fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Title),
            1 => Some(Self::Playing),
            2 => Some(Self::StageClear),
            3 => Some(Self::Paused),
            4 => Some(Self::GameOver),
            _ => None,
        }
    }

    pub(crate) const fn to_byte(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Polarity {
    #[default]
    Solar,
    Void,
}

impl Polarity {
    pub(crate) fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Solar),
            1 => Some(Self::Void),
            _ => None,
        }
    }

    pub(crate) const fn to_byte(self) -> u8 {
        self as u8
    }

    pub const fn opposite(self) -> Self {
        match self {
            Self::Solar => Self::Void,
            Self::Void => Self::Solar,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressionState {
    pub stage: u8,
    pub wave: u8,
    pub lives: u8,
    pub score: u32,
    pub best_score: u32,
    pub state_timer: u16,
    pub leader_clear: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub interceptor_x_q16: i32,
    pub interceptor_velocity_q16: i32,
    pub invulnerability: u8,
    pub phase_cooldown: u8,
    pub beam_charge: u8,
    pub beam_ticks_remaining: u8,
    pub beam_x_q8: i16,
    pub fire_cooldown: u8,
    pub launch_buffer: u8,
    pub beam_buffer: u8,
    pub polarity: Polarity,
    pub phase_buffer: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatState {
    pub combo_multiplier: u8,
    pub combo_age: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormationState {
    pub rng: u32,
    pub formation_left_to_right: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntityState {
    pub shield: [u8; SHIELD_CELLS],
    pub enemies: [Enemy; ENEMY_CAPACITY],
    pub enemy_bolts: [Projectile; ENEMY_BOLT_CAPACITY],
    pub player_bolts: [Projectile; PLAYER_BOLT_CAPACITY],
}

impl Default for EntityState {
    fn default() -> Self {
        Self {
            shield: [MAX_SHIELD_INTEGRITY; SHIELD_CELLS],
            enemies: [Enemy::default(); ENEMY_CAPACITY],
            enemy_bolts: [Projectile::default(); ENEMY_BOLT_CAPACITY],
            player_bolts: [Projectile::default(); PLAYER_BOLT_CAPACITY],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSnapshot {
    pub state: GameState,
    pub paused_from: GameState,
    pub tick: u32,
    pub progression: ProgressionState,
    pub player: PlayerState,
    pub combat: CombatState,
    pub formation: FormationState,
    pub entities: EntityState,
    pub recording: bool,
}

impl Default for GameSnapshot {
    fn default() -> Self {
        Self {
            state: GameState::Title,
            paused_from: GameState::Playing,
            tick: 0,
            progression: ProgressionState {
                stage: FIRST_STAGE,
                wave: FIRST_WAVE,
                lives: MAX_LIVES,
                score: 0,
                best_score: 0,
                state_timer: 0,
                leader_clear: false,
            },
            player: PlayerState {
                interceptor_x_q16: 0,
                interceptor_velocity_q16: 0,
                invulnerability: 0,
                phase_cooldown: 0,
                beam_charge: 0,
                beam_ticks_remaining: 0,
                beam_x_q8: 0,
                fire_cooldown: 0,
                launch_buffer: 0,
                beam_buffer: 0,
                polarity: Polarity::Solar,
                phase_buffer: 0,
            },
            combat: CombatState {
                combo_multiplier: BASE_COMBO_MULTIPLIER,
                combo_age: 0,
            },
            formation: FormationState {
                rng: crate::gameplay::stages::QA_BOT_SEED,
                formation_left_to_right: true,
            },
            entities: EntityState::default(),
            recording: false,
        }
    }
}

impl GameSnapshot {
    pub fn new_run(best_score: u32) -> Self {
        let mut snapshot = Self {
            state: GameState::Playing,
            recording: true,
            progression: ProgressionState {
                best_score,
                ..Self::default().progression
            },
            ..Self::default()
        };
        crate::gameplay::stages::spawn_wave(&mut snapshot);
        snapshot
    }

    pub(crate) fn award_score(&mut self, points: u32) -> u32 {
        if !self.recording {
            return 0;
        }
        self.progression.score = self.progression.score.saturating_add(points);
        self.progression.best_score = self.progression.best_score.max(self.progression.score);
        points
    }

    pub fn active_enemy_count(&self) -> usize {
        self.entities
            .enemies
            .iter()
            .filter(|enemy| enemy.active)
            .count()
    }

    pub fn active_enemy_bolt_count(&self) -> usize {
        self.entities
            .enemy_bolts
            .iter()
            .filter(|bolt| bolt.active)
            .count()
    }

    pub fn active_player_bolt_count(&self) -> usize {
        self.entities
            .player_bolts
            .iter()
            .filter(|bolt| bolt.active)
            .count()
    }

    pub fn shield_integrity(&self) -> u32 {
        self.entities
            .shield
            .iter()
            .map(|value| u32::from(*value))
            .sum()
    }
}
