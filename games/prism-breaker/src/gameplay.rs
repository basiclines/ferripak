#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameState {
    #[default]
    Title,
    Playing,
    StageClear,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputFrame {
    pub move_x: f32,
    pub precision: bool,
    pub launch: bool,
    pub pulse: bool,
    pub pause: bool,
    pub restart: bool,
    pub camera_toggle: bool,
    pub guide_toggle: bool,
    pub quality_cycle: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paddle {
    pub x: f32,
    pub velocity: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Orb {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brick {
    pub id: u16,
    pub hit_points: u8,
    pub prism_core: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guardian {
    pub segments: u8,
    pub ticks_until_sweep: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wave {
    pub stage: u16,
    pub wave: u8,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunRecord {
    pub score: u32,
    pub best_score: u32,
    pub lives: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameEventKind {
    #[default]
    Launch,
    PaddleHit,
    WallHit,
    BrickHit,
    PrismHit,
    OrbSplit,
    LifeLost,
    WaveCleared,
    StageCleared,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub entity_id: u32,
    pub position: [f32; 2],
    pub value: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameplaySnapshot {
    pub state: GameState,
    pub paddle: Paddle,
    pub orbs: Vec<Orb>,
    pub bricks: Vec<Brick>,
    pub guardian: Guardian,
    pub wave: Wave,
    pub record: RunRecord,
    pub tick: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StateError {
    #[default]
    InvalidLength,
    InvalidHeader,
    InvalidChecksum,
    InvalidPayload,
}

pub struct Gameplay {
    snapshot: GameplaySnapshot,
}

impl Gameplay {
    pub fn new() -> Self {
        Self {
            snapshot: GameplaySnapshot {
                state: GameState::Title,
                record: RunRecord {
                    lives: 3,
                    ..RunRecord::default()
                },
                ..GameplaySnapshot::default()
            },
        }
    }

    pub fn step(&mut self, _input: InputFrame) -> Vec<GameEvent> {
        self.snapshot.tick = self.snapshot.tick.wrapping_add(1);
        Vec::new()
    }

    pub fn snapshot(&self) -> &GameplaySnapshot {
        &self.snapshot
    }

    pub fn encode_state(&self) -> [u8; 240] {
        [0; 240]
    }

    pub fn decode_state(_data: &[u8]) -> Result<Self, StateError> {
        Err(StateError::InvalidPayload)
    }
}
