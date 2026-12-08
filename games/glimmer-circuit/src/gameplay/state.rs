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
    pub mode: GameMode,
    pub stage: u8,
    pub wave: u8,
    pub elapsed_ticks: u32,
    pub score: u32,
    pub best_score: u32,
    pub hearts: u8,
    pub combo: u8,
    pub ribbon_charges: u8,
    pub dew_lights: u8,
    pub gate_charge: u8,
    pub gate_open: bool,
    pub player_position: Position,
    pub player_heading: Direction,
    pub hunter_positions: [Position; MAX_HUNTERS],
    pub hunter_count: u8,
    pub light_positions: [Position; DEW_LIGHTS_PER_WAVE],
    pub gate_position: Position,
    pub ribbon: Option<Ribbon>,
    pub warden_plates: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub mode: GameMode,
    pub resume_mode: GameMode,
    pub camera_mode: CameraMode,
    pub stage: u8,
    pub wave: u8,
    pub elapsed_ticks: u32,
    pub score: u32,
    pub best_score: u32,
    pub furthest_stage: u8,
    pub hearts: u8,
    pub combo: u8,
    pub ribbon_charges: u8,
    pub ribbon_pattern_long: bool,
    pub collected_mask: u64,
    pub player_position: Position,
    pub player_heading: Direction,
    pub buffered_direction: Option<Direction>,
    pub buffer_age: u8,
    pub collision_grace: u8,
    pub wave_ticks_remaining: u32,
    pub stage_seed: u32,
    pub wave_seed: u32,
    pub rng_state: u32,
    pub gate: PhaseGate,
    pub gate_charges: [u8; 4],
    pub gate_position: Position,
    pub lights: [DewLight; DEW_LIGHTS_PER_WAVE],
    pub hunters: [Hunter; MAX_HUNTERS],
    pub hunter_count: u8,
    pub ribbon: Option<Ribbon>,
    pub warden_plates: u8,
    pub warden_phase: u8,
    pub warden_phase_timer: u16,
    pub held_mask: u16,
    pub mode_timer: u16,
    pub board: Board,
}

impl GameState {
    pub fn new() -> Self {
        let stage_seed = stages::stage_seed(stages::BASE_SEED, 1).0;
        let wave_seed = stages::wave_seed(stages::StageSeed(stage_seed), 1).0;
        let mut state = Self {
            mode: GameMode::Title,
            resume_mode: GameMode::Playing,
            camera_mode: CameraMode::Overhead,
            stage: 1,
            wave: 1,
            elapsed_ticks: 0,
            score: 0,
            best_score: 0,
            furthest_stage: 1,
            hearts: 3,
            combo: 1,
            ribbon_charges: 0,
            ribbon_pattern_long: false,
            collected_mask: 0,
            player_position: Position::tile(1, 1),
            player_heading: Direction::East,
            buffered_direction: None,
            buffer_age: 0,
            collision_grace: 0,
            wave_ticks_remaining: WAVE_TICKS,
            stage_seed,
            wave_seed,
            rng_state: wave_seed.max(1),
            gate: PhaseGate::default(),
            gate_charges: [0; 4],
            gate_position: Position::default(),
            lights: [DewLight::default(); DEW_LIGHTS_PER_WAVE],
            hunters: [Hunter::default(); MAX_HUNTERS],
            hunter_count: 0,
            ribbon: None,
            warden_plates: 0,
            warden_phase: 0,
            warden_phase_timer: 0,
            held_mask: 0,
            mode_timer: 0,
            board: Board::generated(WaveSeed(wave_seed)),
        };
        state.initialize_wave();
        state
    }

    pub fn snapshot(&self) -> GameSnapshot {
        GameSnapshot {
            mode: self.mode,
            stage: self.stage,
            wave: self.wave,
            elapsed_ticks: self.elapsed_ticks,
            score: self.score,
            best_score: self.best_score,
            hearts: self.hearts,
            combo: self.combo,
            ribbon_charges: self.ribbon_charges,
            dew_lights: self.collected_mask.count_ones() as u8,
            gate_charge: self.gate.charge,
            gate_open: self.gate.open,
            player_position: self.player_position,
            player_heading: self.player_heading,
            hunter_positions: core::array::from_fn(|i| self.hunters[i].position),
            hunter_count: self.hunter_count,
            light_positions: core::array::from_fn(|i| self.lights[i].position),
            gate_position: self.gate_position,
            ribbon: self.ribbon,
            warden_plates: self.warden_plates,
        }
    }

    pub fn initialize_wave(&mut self) {
        self.stage_seed = stages::stage_seed(stages::BASE_SEED, self.stage.max(1)).0;
        self.wave_seed = stages::wave_seed(stages::StageSeed(self.stage_seed), self.wave.max(1)).0;
        self.rng_state = self.wave_seed.max(1);
        self.board = Board::generated(WaveSeed(self.wave_seed));
        self.lights = core::array::from_fn(|index| DewLight {
            position: stages::light_positions(WaveSeed(self.wave_seed))[index],
            collected: false,
        });
        self.gate_position = stages::gate_position(WaveSeed(self.wave_seed));
        self.gate = PhaseGate {
            position: self.gate_position,
            charge: 0,
            open: false,
        };
        self.gate_charges = [0; 4];
        self.hunter_count = stages::hunter_count(self.stage) as u8;
        if self.stage % 3 == 0 && self.wave == 3 {
            self.hunter_count = MAX_HUNTERS as u8;
        }
        self.hunters = core::array::from_fn(|index| Hunter {
            position: Position::tile(11 + (index as i32 % 2) * 2, 9 + (index as i32 / 2) * 2),
            behavior: match index {
                0 => HunterBehavior::Seeker,
                1 => HunterBehavior::Gardener,
                2 => HunterBehavior::Cutoff,
                _ => HunterBehavior::Gatekeeper,
            },
            decision_timer: 0,
        });
        self.collected_mask = 0;
        self.ribbon = None;
        self.warden_plates = u8::from(self.stage % 3 == 0 && self.wave == 3) * 3;
        self.warden_phase = 0;
        self.warden_phase_timer = 0;
        self.wave_ticks_remaining = WAVE_TICKS;
        self.player_position = Position::tile(1, 1);
        self.player_heading = Direction::East;
        self.buffered_direction = None;
        self.buffer_age = 0;
        self.collision_grace = 0;
        self.mode_timer = 0;
    }

    pub fn start_run(&mut self) {
        let best_score = self.best_score;
        let furthest_stage = self.furthest_stage;
        *self = Self::new();
        self.best_score = best_score;
        self.furthest_stage = furthest_stage;
        self.mode = GameMode::Playing;
        self.initialize_wave();
    }

    pub fn collected_count(&self) -> u8 {
        self.collected_mask.count_ones() as u8
    }

    pub fn mark_collected(&mut self, index: usize) {
        self.collected_mask |= 1_u64 << index;
        self.lights[index].collected = true;
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}
