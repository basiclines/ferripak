use crate::gameplay::GameSnapshot;

#[derive(Clone, Copy, Debug, Default)]
pub struct Visuals;

impl Visuals {
    pub const fn new() -> Self {
        Self
    }

    pub fn draw(&mut self, _snapshot: &GameSnapshot) {}
}
