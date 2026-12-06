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
pub struct Meteor {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub has_core: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shot {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GravityCore {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub age: u16,
    pub lifetime: u16,
    pub radius: i32,
}
