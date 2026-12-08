pub const CELL_Q8: i16 = 256;
pub const BOARD_COLUMNS: i16 = 11;
pub const BOARD_ROWS: i16 = 13;
pub const START_ROW: i16 = 0;
pub const MEDIAN_ROW: i16 = 6;
pub const FIRST_ROAD_ROW: i16 = 1;
pub const LAST_ROAD_ROW: i16 = 5;
pub const FIRST_RIVER_ROW: i16 = 7;
pub const LAST_RIVER_ROW: i16 = 11;
pub const DOCK_ROW: i16 = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridPosition {
    pub x: i16,
    pub y: i16,
}

impl GridPosition {
    pub const fn new(x: i16, y: i16) -> Self {
        Self { x, y }
    }

    pub const fn translated(self, direction: Direction) -> Self {
        let (dx, dy) = direction.delta();
        Self::new(self.x + dx, self.y + dy)
    }

    pub const fn x_q8(self) -> i16 {
        self.x * CELL_Q8
    }

    pub const fn y_q8(self) -> i16 {
        self.y * CELL_Q8
    }

    pub const fn from_q8(x: i16, y: i16) -> Self {
        Self::new(x / CELL_Q8, y / CELL_Q8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    North,
    South,
    East,
    West,
}

impl Direction {
    pub const fn delta(self) -> (i16, i16) {
        match self {
            Self::North => (0, 1),
            Self::South => (0, -1),
            Self::East => (1, 0),
            Self::West => (-1, 0),
        }
    }

    pub const fn save_code(self) -> i8 {
        match self {
            Self::West => -1,
            Self::North => -2,
            Self::East => 1,
            Self::South => 2,
        }
    }

    pub const fn from_save_code(code: i8) -> Option<Self> {
        match code {
            -1 => Some(Self::West),
            -2 => Some(Self::North),
            1 => Some(Self::East),
            2 => Some(Self::South),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Courier {
    pub position: GridPosition,
    pub lives: u8,
    pub rewind_charges: u8,
    pub current_q8: (i16, i16),
    pub hop_from_q8: (i16, i16),
    pub hop_to_q8: (i16, i16),
    pub hop_elapsed: u8,
    pub pending: Option<Direction>,
    pub pending_age: u8,
    pub landing_grace: u8,
    pub lethal_grace: u8,
}

impl Courier {
    pub const fn new(position: GridPosition) -> Self {
        let pose = (position.x_q8(), position.y_q8());
        Self {
            position,
            lives: 3,
            rewind_charges: 3,
            current_q8: pose,
            hop_from_q8: pose,
            hop_to_q8: pose,
            hop_elapsed: 0,
            pending: None,
            pending_age: 0,
            landing_grace: 0,
            lethal_grace: 0,
        }
    }

    pub const fn hopping(self) -> bool {
        self.hop_elapsed != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardKind {
    Vehicle,
    Carrier,
    Icebreaker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovingHazard {
    pub kind: HazardKind,
    pub lane: i16,
    pub position_q16: i32,
    pub speed_q16: i32,
    pub direction: Direction,
    pub length_q8: u16,
}
