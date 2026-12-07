#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractBot {
    seed: u32,
}

impl AttractBot {
    pub const fn new(seed: u32) -> Self {
        Self { seed }
    }

    pub const fn seed(&self) -> u32 {
        self.seed
    }
}
