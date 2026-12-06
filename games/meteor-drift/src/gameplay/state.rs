use crate::gameplay::entities::Skiff;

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
pub struct InputFrame {
    pub turn: i8,
    pub thrust: bool,
    pub brake: bool,
    pub fire: bool,
    pub gravity_burst: bool,
    pub pause: bool,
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
}

impl Default for ArenaState {
    fn default() -> Self {
        Self {
            wave_tick: 0,
            radius: 18 << 16,
            shrink_rate: (1 << 16) / 900,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub tick: u64,
    pub rng_state: u32,
    pub mode: GameMode,
    pub pause_return_mode: GameMode,
    pub lives: u8,
    pub flags: u8,
    pub score: u32,
    pub wave: u16,
    pub combat: CombatState,
    pub arena: ArenaState,
    pub skiff: Skiff,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            tick: 0,
            rng_state: 0x4d445233,
            mode: GameMode::Attract,
            pause_return_mode: GameMode::Attract,
            lives: 3,
            flags: 0,
            score: 0,
            wave: 1,
            combat: CombatState::default(),
            arena: ArenaState::default(),
            skiff: Skiff::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSnapshot {
    pub tick: u64,
    pub mode: GameMode,
    pub score: u32,
    pub wave: u16,
    pub skiff: Skiff,
    pub events: Vec<GameEvent>,
}
