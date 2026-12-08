use super::{
    entities::{DewLight, Direction, Hunter, HunterBehavior, PhaseGate, Position, Ribbon},
    stages::{self, Board, DEW_LIGHTS_PER_WAVE, MAX_HUNTERS, WAVE_TICKS, WaveSeed},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GameMode {
    #[default]
    Title = 0,
    Attract = 1,
    Playing = 2,
    StageClear = 3,
    Paused = 4,
    GameOver = 5,
}

impl GameMode {
    pub const fn from_byte(value: u8) -> Option<Self> {
        match value {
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
    Overhead = 0,
    Chase = 1,
}

impl CameraMode {
    pub const fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Overhead),
            1 => Some(Self::Chase),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameSnapshot {
    pub run: RunSnapshot,
    pub timing: TimingSnapshot,
    pub player: PlayerSnapshot,
    pub objectives: ObjectiveSnapshot,
    pub enemies: EnemySnapshot,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunSnapshot {
    pub mode: GameMode,
    pub stage: u8,
    pub wave: u8,
    pub score: u32,
    pub best_score: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimingSnapshot {
    pub elapsed_ticks: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerSnapshot {
    pub hearts: u8,
    pub position: Position,
    pub heading: Direction,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectiveSnapshot {
    pub combo: u8,
    pub ribbon_charges: u8,
    pub dew_lights: u8,
    pub gate_charge: u8,
    pub gate_open: bool,
    pub light_positions: [Position; DEW_LIGHTS_PER_WAVE],
    pub gate_position: Position,
    pub ribbon: Option<Ribbon>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnemySnapshot {
    pub hunter_positions: [Position; MAX_HUNTERS],
    pub hunter_count: u8,
    pub warden_plates: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub run: RunProgress,
    pub player: PlayerState,
    pub input: InputState,
    pub objectives: ObjectiveState,
    pub enemies: EnemyState,
    pub timing: TimingState,
    pub world: StageWorld,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunProgress {
    pub mode: GameMode,
    pub resume_mode: GameMode,
    pub camera_mode: CameraMode,
    pub stage: u8,
    pub wave: u8,
    pub score: u32,
    pub best_score: u32,
    pub furthest_stage: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub hearts: u8,
    pub position: Position,
    pub heading: Direction,
    pub collision_grace: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputState {
    pub buffered_direction: Option<Direction>,
    pub buffer_age: u8,
    pub held_mask: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectiveState {
    pub combo: u8,
    pub ribbon_charges: u8,
    pub ribbon_pattern_long: bool,
    pub collected_mask: u64,
    pub gate: PhaseGate,
    pub gate_charges: [u8; 4],
    pub gate_position: Position,
    pub lights: [DewLight; DEW_LIGHTS_PER_WAVE],
    pub ribbon: Option<Ribbon>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemyState {
    pub hunters: [Hunter; MAX_HUNTERS],
    pub hunter_count: u8,
    pub warden_plates: u8,
    pub warden_phase: u8,
    pub warden_phase_timer: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimingState {
    pub elapsed_ticks: u32,
    pub wave_ticks_remaining: u32,
    pub mode_timer: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageWorld {
    pub stage_seed: u32,
    pub wave_seed: u32,
    pub rng_state: u32,
    pub board: Board,
}

impl GameState {
    pub fn new() -> Self {
        let stage_seed = stages::stage_seed(stages::BASE_SEED, 1).0;
        let wave_seed = stages::wave_seed(stages::StageSeed(stage_seed), 1).0;
        let mut state = Self {
            run: RunProgress {
                mode: GameMode::Title,
                resume_mode: GameMode::Playing,
                camera_mode: CameraMode::Overhead,
                stage: 1,
                wave: 1,
                score: 0,
                best_score: 0,
                furthest_stage: 1,
            },
            player: PlayerState {
                hearts: 3,
                position: Position::tile(1, 1),
                heading: Direction::East,
                collision_grace: 0,
            },
            input: InputState {
                buffered_direction: None,
                buffer_age: 0,
                held_mask: 0,
            },
            objectives: ObjectiveState {
                combo: 1,
                ribbon_charges: 0,
                ribbon_pattern_long: false,
                collected_mask: 0,
                gate: PhaseGate::default(),
                gate_charges: [0; 4],
                gate_position: Position::default(),
                lights: [DewLight::default(); DEW_LIGHTS_PER_WAVE],
                ribbon: None,
            },
            enemies: EnemyState {
                hunters: [Hunter::default(); MAX_HUNTERS],
                hunter_count: 0,
                warden_plates: 0,
                warden_phase: 0,
                warden_phase_timer: 0,
            },
            timing: TimingState {
                elapsed_ticks: 0,
                wave_ticks_remaining: WAVE_TICKS,
                mode_timer: 0,
            },
            world: StageWorld {
                stage_seed,
                wave_seed,
                rng_state: wave_seed.max(1),
                board: Board::generated(WaveSeed(wave_seed)),
            },
        };
        state.initialize_wave();
        state
    }

    pub fn snapshot(&self) -> GameSnapshot {
        GameSnapshot {
            run: RunSnapshot {
                mode: self.run.mode,
                stage: self.run.stage,
                wave: self.run.wave,
                score: self.run.score,
                best_score: self.run.best_score,
            },
            timing: TimingSnapshot {
                elapsed_ticks: self.timing.elapsed_ticks,
            },
            player: PlayerSnapshot {
                hearts: self.player.hearts,
                position: self.player.position,
                heading: self.player.heading,
            },
            objectives: ObjectiveSnapshot {
                combo: self.objectives.combo,
                ribbon_charges: self.objectives.ribbon_charges,
                dew_lights: self.objectives.collected_mask.count_ones() as u8,
                gate_charge: self.objectives.gate.charge,
                gate_open: self.objectives.gate.open,
                light_positions: core::array::from_fn(|i| self.objectives.lights[i].position),
                gate_position: self.objectives.gate_position,
                ribbon: self.objectives.ribbon,
            },
            enemies: EnemySnapshot {
                hunter_positions: core::array::from_fn(|i| self.enemies.hunters[i].position),
                hunter_count: self.enemies.hunter_count,
                warden_plates: self.enemies.warden_plates,
            },
        }
    }

    pub fn initialize_wave(&mut self) {
        self.world.stage_seed = stages::stage_seed(stages::BASE_SEED, self.run.stage.max(1)).0;
        self.world.wave_seed = stages::wave_seed(
            stages::StageSeed(self.world.stage_seed),
            self.run.wave.max(1),
        )
        .0;
        self.world.rng_state = self.world.wave_seed.max(1);
        self.world.board = Board::generated(WaveSeed(self.world.wave_seed));
        self.objectives.lights = core::array::from_fn(|index| DewLight {
            position: stages::light_positions(WaveSeed(self.world.wave_seed))[index],
            collected: false,
        });
        self.objectives.gate_position = stages::gate_position(WaveSeed(self.world.wave_seed));
        self.objectives.gate = PhaseGate {
            position: self.objectives.gate_position,
            charge: 0,
            open: false,
        };
        self.objectives.gate_charges = [0; 4];
        self.enemies.hunter_count = stages::hunter_count(self.run.stage) as u8;
        if self.run.stage % 3 == 0 && self.run.wave == 3 {
            self.enemies.hunter_count = MAX_HUNTERS as u8;
        }
        self.enemies.hunters = core::array::from_fn(|index| Hunter {
            position: Position::tile(11 + (index as i32 % 2) * 2, 9 + (index as i32 / 2) * 2),
            behavior: match index {
                0 => HunterBehavior::Seeker,
                1 => HunterBehavior::Gardener,
                2 => HunterBehavior::Cutoff,
                _ => HunterBehavior::Gatekeeper,
            },
            decision_timer: 0,
        });
        self.objectives.collected_mask = 0;
        self.objectives.ribbon = None;
        self.enemies.warden_plates = u8::from(self.run.stage % 3 == 0 && self.run.wave == 3) * 3;
        self.enemies.warden_phase = 0;
        self.enemies.warden_phase_timer = 0;
        self.timing.wave_ticks_remaining = WAVE_TICKS;
        self.player.position = Position::tile(1, 1);
        self.player.heading = Direction::East;
        self.input.buffered_direction = None;
        self.input.buffer_age = 0;
        self.player.collision_grace = 0;
        self.timing.mode_timer = 0;
    }

    pub fn start_run(&mut self) {
        let best_score = self.run.best_score;
        let furthest_stage = self.run.furthest_stage;
        *self = Self::new();
        self.run.best_score = best_score;
        self.run.furthest_stage = furthest_stage;
        self.run.mode = GameMode::Playing;
        self.initialize_wave();
    }

    pub fn collected_count(&self) -> u8 {
        self.objectives.collected_mask.count_ones() as u8
    }

    pub fn mark_collected(&mut self, index: usize) {
        self.objectives.collected_mask |= 1_u64 << index;
        self.objectives.lights[index].collected = true;
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}
