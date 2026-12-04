use crate::gameplay::InputFrame;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QaBot {
    pub seed: u32,
    pub tick: u32,
}

impl QaBot {
    pub const fn new(seed: u32) -> Self {
        Self { seed, tick: 0 }
    }

    pub fn next_input(&mut self) -> InputFrame {
        self.tick = self.tick.wrapping_add(1);
        InputFrame::default()
    }
}
