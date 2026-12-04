#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameState {
    #[default]
    Title,
    Playing,
    StageClear,
    Paused,
    GameOver,
}

impl GameState {
    pub(crate) fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Title),
            1 => Some(Self::Playing),
            2 => Some(Self::StageClear),
            3 => Some(Self::Paused),
            4 => Some(Self::GameOver),
            _ => None,
        }
    }

    pub(crate) fn to_byte(self) -> u8 {
        match self {
            Self::Title => 0,
            Self::Playing => 1,
            Self::StageClear => 2,
            Self::Paused => 3,
            Self::GameOver => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Polarity {
    #[default]
    Solar,
    Void,
}

impl Polarity {
    pub(crate) fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Solar),
            1 => Some(Self::Void),
            _ => None,
        }
    }

    pub(crate) fn to_byte(self) -> u8 {
        match self {
            Self::Solar => 0,
            Self::Void => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameSnapshot {
    pub state: GameState,
    pub tick: u32,
    pub interceptor_x_q16: i32,
    pub interceptor_velocity_q16: i32,
    pub score: u32,
    pub best_score: u32,
    pub lives: u8,
    pub polarity: Polarity,
    pub beam_charge: u8,
}
