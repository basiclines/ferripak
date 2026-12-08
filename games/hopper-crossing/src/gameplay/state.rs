use super::entities::{Courier, Direction, GridPosition};

pub const HISTORY_TICKS: usize = 120;
pub const TICKS_PER_SECOND: u16 = 60;
pub const STAGE_TICKS: u32 = 4_500;
pub const ATTRACT_TICKS: u16 = 1_800;
pub const ATTRACT_SEED: u32 = 0x4843_5033;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GameMode {
    Title = 0,
    Attract = 1,
    #[default]
    Playing = 2,
    StageClear = 3,
    Paused = 4,
    GameOver = 5,
}

impl GameMode {
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Title),
            1 => Some(Self::Attract),
            2 => Some(Self::Playing),
            3 => Some(Self::StageClear),
            4 => Some(Self::Paused),
            5 => Some(Self::GameOver),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum CameraMode {
    #[default]
    ArcadeOverhead = 0,
    DynamicChase = 1,
}

impl CameraMode {
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::ArcadeOverhead),
            1 => Some(Self::DynamicChase),
            _ => None,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::ArcadeOverhead => Self::DynamicChase,
            Self::DynamicChase => Self::ArcadeOverhead,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub mode: GameMode,
    pub camera_mode: CameraMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryRecord {
    pub tick: u32,
    pub courier: CourierHistory,
    pub run: RunHistory,
    pub world: WorldHistory,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CourierHistory {
    pub current_q8: (i16, i16),
    pub hop_from_q8: (i16, i16),
    pub hop_to_q8: (i16, i16),
    pub hop_elapsed: u8,
    pub player_flags: u8,
    pub pending: Option<Direction>,
    pub pending_age: u8,
    pub lethal_grace: u8,
    pub lives: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunHistory {
    pub target: u8,
    pub deliveries: u8,
    pub score: u32,
    pub timer_ticks: u16,
    pub combo: u8,
    pub rng_state: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldHistory {
    pub lane_phases: [u16; 10],
    pub pickup_mask: u32,
    pub carrier_lane: i8,
    pub carrier_slot: u8,
    pub carrier_offset: u16,
    pub held_input: u16,
}

impl Default for HistoryRecord {
    fn default() -> Self {
        Self {
            tick: 0,
            courier: CourierHistory::default(),
            run: RunHistory::default(),
            world: WorldHistory {
                carrier_lane: -1,
                ..WorldHistory::default()
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSnapshot {
    pub tick: u32,
    pub session: SessionSnapshot,
    pub courier: Courier,
    pub score: u32,
    pub stage_ticks: u32,
    pub stage: u8,
    pub wave: u8,
    pub deliveries: u8,
    pub target: u8,
    pub timer_ticks: u16,
    pub stage_seed: u32,
    pub lane_phases: [u16; 10],
    pub pickup_mask: u32,
    pub hop_active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunProgress {
    pub stage: u8,
    pub wave: u8,
    pub deliveries: u8,
    pub target: u8,
    pub combo: u8,
    pub timer_ticks: u16,
    pub stage_clear_ticks: u16,
    pub stage_seed: u32,
    pub rng_state: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldState {
    pub lane_phases: [u16; 10],
    pub pickup_mask: u32,
    pub carrier_lane: i8,
    pub carrier_slot: u8,
    pub carrier_offset: u16,
    pub held_input: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewindState {
    pub committed_lives: u32,
    pub reward_ledger: [u8; 48],
    pub history: [HistoryRecord; HISTORY_TICKS],
    pub history_head: u16,
    pub history_count: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub tick: u32,
    pub mode: GameMode,
    pub camera_mode: CameraMode,
    pub courier: Courier,
    pub score: u32,
    pub best_score: u32,
    pub run: RunProgress,
    pub world: WorldState,
    pub rewind: RewindState,
}

impl GameState {
    pub fn new() -> Self {
        Self::with_seed(ATTRACT_SEED, GameMode::Playing)
    }

    pub fn new_title() -> Self {
        let mut state = Self::with_seed(ATTRACT_SEED, GameMode::Title);
        state.run.timer_ticks = 300;
        state
    }

    pub fn new_attract(seed: u32) -> Self {
        let mut state = Self::with_seed(seed, GameMode::Attract);
        state.courier.rewind_charges = 9;
        state
    }

    pub fn with_seed(seed: u32, mode: GameMode) -> Self {
        let stage_seed = if seed == 0 { ATTRACT_SEED } else { seed };
        let mut state = Self {
            tick: 0,
            mode,
            camera_mode: CameraMode::default(),
            courier: Courier::new(GridPosition::new(5, 0)),
            score: 0,
            best_score: 0,
            run: RunProgress {
                stage: 1,
                wave: 1,
                deliveries: 0,
                target: (stage_seed % 3) as u8,
                combo: 0,
                timer_ticks: STAGE_TICKS as u16,
                stage_clear_ticks: 0,
                stage_seed,
                rng_state: stage_seed,
            },
            world: WorldState {
                lane_phases: [0; 10],
                pickup_mask: 0,
                carrier_lane: -1,
                carrier_slot: 0,
                carrier_offset: 0,
                held_input: 0,
            },
            rewind: RewindState {
                committed_lives: 0,
                reward_ledger: [0; 48],
                history: [HistoryRecord::default(); HISTORY_TICKS],
                history_head: 0,
                history_count: 0,
            },
        };
        super::stages::initialize(&mut state);
        state
    }

    pub fn snapshot(&self) -> GameSnapshot {
        GameSnapshot {
            tick: self.tick,
            session: SessionSnapshot {
                mode: self.mode,
                camera_mode: self.camera_mode,
            },
            courier: self.courier,
            score: self.score,
            stage_ticks: STAGE_TICKS.saturating_sub(u32::from(self.run.timer_ticks)),
            stage: self.run.stage,
            wave: self.run.wave,
            deliveries: self.run.deliveries,
            target: self.run.target,
            timer_ticks: self.run.timer_ticks,
            stage_seed: self.run.stage_seed,
            lane_phases: self.world.lane_phases,
            pickup_mask: self.world.pickup_mask,
            hop_active: self.courier.hopping(),
        }
    }

    pub fn clear_history(&mut self) {
        self.rewind.history = [HistoryRecord::default(); HISTORY_TICKS];
        self.rewind.history_head = 0;
        self.rewind.history_count = 0;
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}
