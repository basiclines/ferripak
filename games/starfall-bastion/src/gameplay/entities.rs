use crate::gameplay::Polarity;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interceptor {
    pub x_q16: i32,
    pub velocity_q16: i32,
    pub lives: u8,
    pub polarity: Polarity,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FormationUnit {
    pub id: u8,
    pub lane: u8,
    pub row: u8,
    pub hit_points: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Projectile {
    pub x_q8: i16,
    pub z_q8: i16,
    pub vx_q8: i16,
    pub vz_q8: i16,
    pub lifetime: u16,
    pub polarity: Polarity,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShieldCell {
    pub integrity: u8,
}
