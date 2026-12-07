use super::rules::{WELL_DEPTH, WELL_HEIGHT, WELL_WIDTH};

pub const CELL_COUNT: usize = WELL_WIDTH as usize * WELL_DEPTH as usize * WELL_HEIGHT as usize;
pub const BOARD_WORDS: usize = CELL_COUNT / u64::BITS as usize;
pub const SHARD_CELLS: usize = 4;
pub const BAG_SIZE: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GameMode {
    #[default]
    Title = 0,
    Playing = 1,
    StageClear = 2,
    Paused = 3,
    GameOver = 4,
}

impl TryFrom<u8> for GameMode {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Title),
            1 => Ok(Self::Playing),
            2 => Ok(Self::StageClear),
            3 => Ok(Self::Paused),
            4 => Ok(Self::GameOver),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Gravity {
    #[default]
    PositiveX = 0,
    PositiveZ = 1,
    NegativeX = 2,
    NegativeZ = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GameEvent {
    Moved = 0,
    ShardRotated = 1,
    Held = 2,
    GravityChanged = 3,
    Shockwave = 4,
    HardDrop = 5,
    Locked = 6,
    LayerCleared = 7,
    Cascade = 8,
    StageAdvanced = 9,
    Paused = 10,
    GameOver = 11,
}

impl GameEvent {
    pub const fn flag(self) -> u16 {
        1 << self as u8
    }
}

impl Gravity {
    pub const fn next(self) -> Self {
        match self {
            Self::PositiveX => Self::PositiveZ,
            Self::PositiveZ => Self::NegativeX,
            Self::NegativeX => Self::NegativeZ,
            Self::NegativeZ => Self::PositiveX,
        }
    }

    pub const fn delta(self) -> Coord {
        match self {
            Self::PositiveX => Coord::new(1, 0, 0),
            Self::PositiveZ => Coord::new(0, 0, 1),
            Self::NegativeX => Coord::new(-1, 0, 0),
            Self::NegativeZ => Coord::new(0, 0, -1),
        }
    }

    pub const fn axis(self) -> usize {
        match self {
            Self::PositiveX | Self::NegativeX => 0,
            Self::PositiveZ | Self::NegativeZ => 2,
        }
    }

    pub const fn is_positive(self) -> bool {
        matches!(self, Self::PositiveX | Self::PositiveZ)
    }
}

impl TryFrom<u8> for Gravity {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::PositiveX),
            1 => Ok(Self::PositiveZ),
            2 => Ok(Self::NegativeX),
            3 => Ok(Self::NegativeZ),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Coord {
    pub x: i8,
    pub y: i8,
    pub z: i8,
}

impl Coord {
    pub const fn new(x: i8, y: i8, z: i8) -> Self {
        Self { x, y, z }
    }

    pub const fn shifted(self, delta: Self) -> Self {
        Self::new(self.x + delta.x, self.y + delta.y, self.z + delta.z)
    }

    pub const fn components(self) -> [i8; 3] {
        [self.x, self.y, self.z]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shard {
    pub cells: [Coord; SHARD_CELLS],
    pub anchor: Coord,
    pub orientation: u8,
    pub family: u8,
}

impl Shard {
    pub const fn new(cells: [Coord; SHARD_CELLS], family: u8) -> Self {
        Self {
            cells,
            anchor: Coord::new(0, 0, 0),
            orientation: 0,
            family,
        }
    }

    pub const fn at_anchor(mut self, anchor: Coord) -> Self {
        self.anchor = anchor;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub words: [u64; BOARD_WORDS],
}

impl Board {
    pub fn contains(&self, cell: Coord) -> bool {
        Self::index(cell).is_some_and(|index| self.words[index / 64] & (1 << (index % 64)) != 0)
    }

    pub fn set(&mut self, cell: Coord, occupied: bool) -> bool {
        let Some(index) = Self::index(cell) else {
            return false;
        };
        let bit = 1u64 << (index % 64);
        if occupied {
            self.words[index / 64] |= bit;
        } else {
            self.words[index / 64] &= !bit;
        }
        true
    }

    pub fn occupied_count(&self) -> u32 {
        self.words.iter().map(|word| word.count_ones()).sum()
    }

    pub const fn index(cell: Coord) -> Option<usize> {
        if cell.x < 0
            || cell.x >= WELL_WIDTH as i8
            || cell.y < 0
            || cell.y >= WELL_HEIGHT as i8
            || cell.z < 0
            || cell.z >= WELL_DEPTH as i8
        {
            return None;
        }
        Some(
            cell.z as usize * WELL_HEIGHT as usize * WELL_WIDTH as usize
                + cell.y as usize * WELL_WIDTH as usize
                + cell.x as usize,
        )
    }

    pub fn cell_at(index: usize) -> Option<Coord> {
        if index >= CELL_COUNT {
            return None;
        }
        let x = index % WELL_WIDTH as usize;
        let y = (index / WELL_WIDTH as usize) % WELL_HEIGHT as usize;
        let z = index / (WELL_WIDTH as usize * WELL_HEIGHT as usize);
        Some(Coord::new(x as i8, y as i8, z as i8))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameSnapshot {
    pub frame: u64,
    pub score: u64,
    pub best_score: u64,
    pub stage: u16,
    pub combo: u16,
    pub charge: u8,
    pub mode: GameMode,
    pub gravity: Gravity,
    pub occupied: [u64; BOARD_WORDS],
    pub active: Option<Shard>,
    pub ghost: Option<Shard>,
    pub next: Option<Shard>,
    pub held: Option<Shard>,
    pub cleared_layers: u32,
}

pub const INPUT_MOVE_NEG_U: u16 = 1 << 0;
pub const INPUT_MOVE_POS_U: u16 = 1 << 1;
pub const INPUT_MOVE_NEG_V: u16 = 1 << 2;
pub const INPUT_MOVE_POS_V: u16 = 1 << 3;
pub const INPUT_SOFT_DROP: u16 = 1 << 4;
pub const INPUT_HARD_DROP: u16 = 1 << 5;
pub const INPUT_ROTATE_SHARD: u16 = 1 << 6;
pub const INPUT_HOLD: u16 = 1 << 7;
pub const INPUT_ROTATE_GRAVITY: u16 = 1 << 8;
pub const INPUT_SHOCKWAVE: u16 = 1 << 9;
pub const INPUT_START: u16 = 1 << 10;
pub const INPUT_SELECT: u16 = 1 << 11;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub buttons: u16,
}
