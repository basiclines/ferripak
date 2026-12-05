use super::{
    Direction,
    rules::InputFrame,
    state::{GameMode, GameSnapshot},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractDriver {
    decisions: u32,
}

impl AttractDriver {
    pub const fn new() -> Self {
        Self { decisions: 0 }
    }

    pub fn intent(&mut self, snapshot: &GameSnapshot) -> InputFrame {
        if snapshot.mode != GameMode::Attract || snapshot.tick % 10 != 0 {
            return InputFrame::default();
        }

        self.decisions = self.decisions.wrapping_add(1);
        let hop = if snapshot.courier.position.y < 8 {
            Direction::North
        } else if self.decisions % 2 == 0 {
            Direction::East
        } else {
            Direction::West
        };
        InputFrame {
            hop: Some(hop),
            ..InputFrame::default()
        }
    }
}
