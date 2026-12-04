use crate::gameplay::Polarity;

pub(crate) const BASE_ENEMY_HIT_POINTS: u8 = 1;
pub(crate) const MAX_ENEMY_HIT_POINTS: u8 = 2;
pub(crate) const MAX_ENEMY_LANE_INDEX: u8 = 13;
pub(crate) const MAX_ENEMY_ROW_INDEX: u8 = 7;
pub(crate) const MAX_ENEMY_LATERAL_VELOCITY_Q8: i16 = 614;
pub(crate) const MAX_PROJECTILE_LATERAL_VELOCITY_Q8: i16 = 64;
pub(crate) const MAX_PROJECTILE_DEPTH_VELOCITY_Q8: i16 = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum EnemyKind {
    #[default]
    Prism,
    Needle,
    Bulwark,
    Leader,
}

impl EnemyKind {
    pub(crate) fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Prism),
            1 => Some(Self::Needle),
            2 => Some(Self::Bulwark),
            3 => Some(Self::Leader),
            _ => None,
        }
    }

    pub(crate) const fn to_byte(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Enemy {
    pub active: bool,
    pub diving: bool,
    pub kind: EnemyKind,
    pub lane: u8,
    pub row: u8,
    pub hit_points: u8,
    pub x_q8: i16,
    pub z_q8: i16,
    pub vx_q8: i16,
    pub action_timer: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Projectile {
    pub active: bool,
    pub polarity: Polarity,
    pub x_q8: i16,
    pub z_q8: i16,
    pub vx_q8: i16,
    pub vz_q8: i16,
    pub lifetime: u16,
}
