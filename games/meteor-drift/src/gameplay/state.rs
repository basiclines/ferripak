use crate::gameplay::entities::{GravityCore, Meteor, Shot, Skiff};
use crate::gameplay::tuning::{ARENA_RADIUS_START, ARENA_SHRINK_RATE};

pub const METEOR_CAPACITY: usize = 80;
pub const SHOT_CAPACITY: usize = 32;
pub const CORE_CAPACITY: usize = 32;
pub const RUN_SEED: u32 = 0x4d44_5233;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GameMode {
    #[default]
    Attract = 0,
    Playing = 1,
    Paused = 2,
    StageClear = 3,
    GameOver = 4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum BotMode {
    #[default]
    Off = 0,
    Attract = 1,
    QualityAssurance = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub turn: i8,
    pub thrust: bool,
    pub brake: bool,
    pub fire: bool,
    pub gravity_burst: bool,
    pub pause: bool,
    pub start: bool,
    pub select: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEvent {
    Menu,
    Thrust,
    PulseFired,
    MeteorHit,
    CoreReveal,
    GravityBurst,
    BoundaryWarning,
    WaveClear,
    ShipLoss,
    QualityChanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombatState {
    pub combo: u16,
    pub combo_timer: u16,
    pub fire_cooldown: u16,
    pub burst_cooldown: u16,
    pub burst_charge: u16,
}

impl Default for CombatState {
    fn default() -> Self {
        Self {
            combo: 1,
            combo_timer: 0,
            fire_cooldown: 0,
            burst_cooldown: 0,
            burst_charge: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArenaState {
    pub wave_tick: u32,
    pub radius: i32,
    pub shrink_rate: i32,
    pub warned: bool,
}

impl Default for ArenaState {
    fn default() -> Self {
        Self {
            wave_tick: 0,
            radius: ARENA_RADIUS_START,
            shrink_rate: ARENA_SHRINK_RATE,
            warned: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotState {
    pub mode: BotMode,
    pub decision_timer: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityPools {
    pub meteors: [Meteor; METEOR_CAPACITY],
    pub shots: [Shot; SHOT_CAPACITY],
    pub cores: [GravityCore; CORE_CAPACITY],
}

impl Default for EntityPools {
    fn default() -> Self {
        Self {
            meteors: [Meteor::default(); METEOR_CAPACITY],
            shots: [Shot::default(); SHOT_CAPACITY],
            cores: [GravityCore::default(); CORE_CAPACITY],
        }
    }
}

impl EntityPools {
    pub(crate) fn active_meteor_count(&self) -> usize {
        self.meteors.iter().filter(|meteor| meteor.active).count()
    }

    pub(crate) fn active_shot_count(&self) -> usize {
        self.shots.iter().filter(|shot| shot.active).count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub tick: u64,
    pub rng_state: u32,
    pub next_entity_id: u32,
    pub mode: GameMode,
    pub pause_return_mode: GameMode,
    pub lives: u8,
    pub flags: u8,
    pub score: u32,
    pub wave: u16,
    pub combat: CombatState,
    pub arena: ArenaState,
    pub skiff: Skiff,
    pub bot: BotState,
    pub entities: EntityPools,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            tick: 0,
            rng_state: RUN_SEED,
            next_entity_id: 1,
            mode: GameMode::Attract,
            pause_return_mode: GameMode::Attract,
            lives: 3,
            flags: 0,
            score: 0,
            wave: 1,
            combat: CombatState::default(),
            arena: ArenaState::default(),
            skiff: Skiff::default(),
            bot: BotState::default(),
            entities: EntityPools::default(),
        }
    }
}

impl GameState {
    pub(crate) fn random_u32(&mut self) -> u32 {
        let mut value = self.rng_state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.rng_state = value.max(1);
        self.rng_state
    }

    pub(crate) fn random_range(&mut self, minimum: u32, maximum: u32) -> u32 {
        minimum + self.random_u32() % (maximum - minimum + 1)
    }

    pub(crate) fn allocate_id(&mut self) -> u32 {
        let id = self.next_entity_id.max(1);
        self.next_entity_id = id.wrapping_add(1).max(1);
        id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSnapshot {
    pub tick: u64,
    pub mode: GameMode,
    pub score: u32,
    pub wave: u16,
    pub lives: u8,
    pub combo: u16,
    pub burst_charge: u16,
    pub arena_radius: i32,
    pub skiff: Skiff,
    pub meteors: Vec<Meteor>,
    pub shots: Vec<Shot>,
    pub cores: Vec<GravityCore>,
    pub events: Vec<GameEvent>,
}

impl GameSnapshot {
    pub fn from_state(state: &GameState, events: Vec<GameEvent>) -> Self {
        Self {
            tick: state.tick,
            mode: state.mode,
            score: state.score,
            wave: state.wave,
            lives: state.lives,
            combo: state.combat.combo,
            burst_charge: state.combat.burst_charge,
            arena_radius: state.arena.radius,
            skiff: state.skiff.clone(),
            meteors: state
                .entities
                .meteors
                .iter()
                .copied()
                .filter(|item| item.active)
                .collect(),
            shots: state
                .entities
                .shots
                .iter()
                .copied()
                .filter(|item| item.active)
                .collect(),
            cores: state
                .entities
                .cores
                .iter()
                .copied()
                .filter(|item| item.active)
                .collect(),
            events,
        }
    }
}
