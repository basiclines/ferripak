#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    North,
    South,
    West,
    #[default]
    East,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunter {
    pub position: Position,
    pub behavior: HunterBehavior,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunterBehavior {
    Seeker,
    Gardener,
    Cutoff,
    Gatekeeper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DewLight {
    pub position: Position,
    pub collected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ribbon {
    pub origin: Position,
    pub heading: Direction,
    pub length: u8,
    pub ticks_remaining: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhaseGate {
    pub position: Position,
    pub charge: u8,
    pub open: bool,
}
