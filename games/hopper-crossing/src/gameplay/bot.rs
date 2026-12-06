use super::{
    Direction,
    rules::{self, InputFrame},
    stages,
    state::{GameMode, GameSnapshot},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractDriver;

impl AttractDriver {
    pub const fn new() -> Self {
        Self
    }

    pub fn intent(&self, snapshot: &GameSnapshot) -> InputFrame {
        if snapshot.session.mode != GameMode::Attract || snapshot.hop_active {
            return InputFrame::default();
        }

        let position = snapshot.courier.position;
        let desired = if position.y < 12 {
            Direction::North
        } else if position.x < stages::dock_x(snapshot.target) {
            Direction::East
        } else if position.x > stages::dock_x(snapshot.target) {
            Direction::West
        } else {
            Direction::South
        };
        if rules::path_is_safe(snapshot, desired) || snapshot.tick % 18 == 0 {
            return InputFrame {
                hop: Some(desired),
                ..InputFrame::default()
            };
        }

        let alternatives = [
            Direction::West,
            Direction::East,
            Direction::North,
            Direction::South,
        ];
        let offset = (snapshot.tick as usize / 18) % alternatives.len();
        for index in 0..alternatives.len() {
            let candidate = alternatives[(index + offset) % alternatives.len()];
            if candidate != desired && rules::path_is_safe(snapshot, candidate) {
                return InputFrame {
                    hop: Some(candidate),
                    ..InputFrame::default()
                };
            }
        }
        InputFrame::default()
    }
}
