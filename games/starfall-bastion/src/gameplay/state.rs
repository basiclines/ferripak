use crate::gameplay::entities::{Enemy, Projectile};

pub const SHIELD_COLUMNS: usize = 7;
pub const SHIELD_ROWS: usize = 5;
pub const SHIELD_CELLS: usize = SHIELD_COLUMNS * SHIELD_ROWS;
pub const ENEMY_CAPACITY: usize = 56;
pub const ENEMY_BOLT_CAPACITY: usize = 12;
pub const PLAYER_BOLT_CAPACITY: usize = 3;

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
pub struct GameSnapshot {
    pub state: GameState,
    pub paused_from: GameState,
    pub tick: u32,
    pub stage: u8,
    pub wave: u8,
    pub lives: u8,
    pub combo_multiplier: u8,
    pub invulnerability: u8,
    pub phase_cooldown: u8,
    pub beam_charge: u8,
    pub fire_cooldown: u8,
    pub launch_buffer: u8,
    pub beam_buffer: u8,
    pub score: u32,
    pub best_score: u32,
    pub interceptor_x_q16: i32,
    pub interceptor_velocity_q16: i32,
    pub combo_age: u8,
    pub state_timer: u16,
    pub rng: u32,
    pub polarity: Polarity,
    pub formation_left_to_right: bool,
    pub leader_clear: bool,
    pub recording: bool,
    pub phase_buffer: u8,
    pub shield: [u8; SHIELD_CELLS],
    pub enemies: [Enemy; ENEMY_CAPACITY],
    pub enemy_bolts: [Projectile; ENEMY_BOLT_CAPACITY],
    pub player_bolts: [Projectile; PLAYER_BOLT_CAPACITY],
}

impl Default for GameSnapshot {
    fn default() -> Self {
        Self {
            state: GameState::Title,
            paused_from: GameState::Playing,
            tick: 0,
            stage: 1,
            wave: 1,
            lives: 3,
            combo_multiplier: 1,
            invulnerability: 0,
            phase_cooldown: 0,
            beam_charge: 0,
            fire_cooldown: 0,
            launch_buffer: 0,
            beam_buffer: 0,
            score: 0,
            best_score: 0,
            interceptor_x_q16: 0,
            interceptor_velocity_q16: 0,
            combo_age: 0,
            state_timer: 0,
            rng: crate::gameplay::stages::QA_BOT_SEED,
            polarity: Polarity::Solar,
            formation_left_to_right: true,
            leader_clear: false,
            recording: false,
            phase_buffer: 0,
            shield: [2; SHIELD_CELLS],
            enemies: [Enemy::default(); ENEMY_CAPACITY],
            enemy_bolts: [Projectile::default(); ENEMY_BOLT_CAPACITY],
            player_bolts: [Projectile::default(); PLAYER_BOLT_CAPACITY],
        }
    }
}

impl GameSnapshot {
    pub fn new_run(best_score: u32) -> Self {
        let mut snapshot = Self {
            state: GameState::Playing,
            recording: true,
            best_score,
            ..Self::default()
        };
        crate::gameplay::stages::spawn_wave(&mut snapshot);
        snapshot
    }

    pub fn active_enemy_count(&self) -> usize {
        self.enemies.iter().filter(|enemy| enemy.active).count()
    }

    pub fn active_enemy_bolt_count(&self) -> usize {
        self.enemy_bolts.iter().filter(|bolt| bolt.active).count()
    }

    pub fn active_player_bolt_count(&self) -> usize {
        self.player_bolts.iter().filter(|bolt| bolt.active).count()
    }

    pub fn shield_integrity(&self) -> u32 {
        self.shield.iter().map(|value| u32::from(*value)).sum()
    }
}
