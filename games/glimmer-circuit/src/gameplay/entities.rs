pub const UNITS_PER_TILE: i32 = 6_000;
pub const PLAYER_STEP: i32 = 300;
pub const HUNTER_STEP: i32 = 240;
pub const COLLISION_RADIUS: i32 = 2_400;
pub const NEAR_MISS_RADIUS: i32 = 3_600;
pub(super) const WARDEN_RECOIL_FLAG: u8 = 0x80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn tile(x: i32, y: i32) -> Self {
        Self::new(x * UNITS_PER_TILE, y * UNITS_PER_TILE)
    }

    pub fn tile_xy(self) -> (i32, i32) {
        (
            self.x.div_euclid(UNITS_PER_TILE),
            self.y.div_euclid(UNITS_PER_TILE),
        )
    }

    pub fn distance_squared(self, other: Self) -> i64 {
        let dx = i64::from(self.x) - i64::from(other.x);
        let dy = i64::from(self.y) - i64::from(other.y);
        dx * dx + dy * dy
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    North = 0,
    South = 1,
    West = 2,
    #[default]
    East = 3,
}

impl Direction {
    pub const fn delta(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::South => (0, 1),
            Self::West => (-1, 0),
            Self::East => (1, 0),
        }
    }

    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    pub const fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::North),
            1 => Some(Self::South),
            2 => Some(Self::West),
            3 => Some(Self::East),
            _ => None,
        }
    }

    pub const fn moved(self, position: Position, tiles: i32) -> Position {
        let (dx, dy) = self.delta();
        Position::new(
            position.x + dx * tiles * UNITS_PER_TILE,
            position.y + dy * tiles * UNITS_PER_TILE,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum HunterBehavior {
    #[default]
    Seeker = 0,
    Gardener = 1,
    Cutoff = 2,
    Gatekeeper = 3,
}

impl HunterBehavior {
    pub const fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Seeker),
            1 => Some(Self::Gardener),
            2 => Some(Self::Cutoff),
            3 => Some(Self::Gatekeeper),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hunter {
    pub position: Position,
    pub behavior: HunterBehavior,
    pub decision_timer: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DewLight {
    pub position: Position,
    pub collected: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ribbon {
    pub origin: Position,
    pub heading: Direction,
    pub length: u8,
    pub ticks_remaining: u16,
    pub gate_id: u8,
}

impl Ribbon {
    pub const fn endpoint(self) -> Position {
        self.heading.moved(self.origin, self.length as i32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhaseGate {
    pub position: Position,
    pub charge: u8,
    pub open: bool,
}
