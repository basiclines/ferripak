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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Courier {
    pub position: GridPosition,
    pub lives: u8,
    pub rewind_charges: u8,
}

impl Courier {
    pub const fn new(position: GridPosition) -> Self {
        Self {
            position,
            lives: 3,
            rewind_charges: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardKind {
    Vehicle,
    Carrier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovingHazard {
    pub kind: HazardKind,
    pub lane: i16,
    pub position_q16: i32,
    pub speed_q16: i32,
    pub direction: Direction,
}
