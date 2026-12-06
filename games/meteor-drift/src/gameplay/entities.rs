#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skiff {
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub heading: u16,
    pub immunity: u16,
    pub respawn: u16,
    pub hit_stop: u16,
    pub buffered_fire: u16,
    pub buffered_burst: u16,
    pub held_buttons: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum MeteorSize {
    #[default]
    Large = 0,
    Medium = 1,
    Small = 2,
}

impl MeteorSize {
    pub const fn radius(self) -> i32 {
        match self {
            Self::Large => 104_858,
            Self::Medium => 55_706,
            Self::Small => 27_525,
        }
    }

    pub const fn score(self) -> u32 {
        match self {
            Self::Large => 10,
            Self::Medium => 30,
            Self::Small => 70,
        }
    }

    pub const fn hit_stop(self) -> u16 {
        match self {
            Self::Large => 3,
            Self::Medium => 2,
            Self::Small => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Meteor {
    pub active: bool,
    pub size: MeteorSize,
    pub has_core: bool,
    pub anchor: bool,
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub heading: u16,
    pub spin: i16,
    pub integrity: u16,
    pub age: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shot {
    pub active: bool,
    pub bent: bool,
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub age: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GravityCore {
    pub active: bool,
    pub burst: bool,
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub age: u16,
    pub lifetime: u16,
    pub radius: i32,
}
