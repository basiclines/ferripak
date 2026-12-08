use crate::gameplay::GameSnapshot;

#[derive(Default)]
pub struct Scene;

impl Scene {
    pub fn new() -> Self {
        Self
    }

    pub fn draw(&mut self, _snapshot: &GameSnapshot) {}
}
