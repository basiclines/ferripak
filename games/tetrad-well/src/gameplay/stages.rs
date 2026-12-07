use super::entities::{BAG_SIZE, Coord, Shard};

const SHAPES: [[Coord; 4]; BAG_SIZE] = [
    [c(0, 0), c(1, 0), c(1, 1), c(2, 1)],
    [c(0, 0), c(0, 1), c(1, 1), c(2, 1)],
    [c(0, 0), c(1, 0), c(2, 0), c(2, 1)],
    [c(0, 0), c(1, 0), c(1, 1), c(1, 2)],
    [c(0, 0), c(1, 0), c(2, 0), c(1, 1)],
    [c(0, 0), c(1, 0), c(2, 0), c(0, 1)],
    [c(0, 0), c(0, 1), c(0, 2), c(1, 2)],
    [c(0, 0), c(1, 0), c(1, 1), c(2, 2)],
    [c(0, 0), c(0, 1), c(1, 1), c(1, 2)],
    [c(0, 0), c(1, 0), c(2, 0), c(3, 0)],
    [c(0, 0), c(1, 0), c(1, 1), c(2, 1)],
    [c(0, 0), c(0, 1), c(1, 1), c(2, 1)],
];

const fn c(x: i8, y: i8) -> Coord {
    Coord::new(x, y, 0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u32,
}

impl DeterministicRng {
    pub const fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0xA341_316C } else { seed },
        }
    }

    pub const fn state(self) -> u32 {
        self.state
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut value = self.state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.state = value;
        value
    }

    pub fn range(&mut self, upper: usize) -> usize {
        if upper == 0 {
            0
        } else {
            self.next_u32() as usize % upper
        }
    }
}

pub fn shuffled_bag(seed: u32) -> ([Shard; BAG_SIZE], u32) {
    let mut rng = DeterministicRng::new(seed);
    let mut families: [u8; BAG_SIZE] = core::array::from_fn(|index| index as u8);
    for index in (1..BAG_SIZE).rev() {
        families.swap(index, rng.range(index + 1));
    }
    let bag = core::array::from_fn(|index| {
        let family = families[index];
        Shard::new(SHAPES[family as usize], family)
    });
    (bag, rng.state())
}

pub const fn palette_band(stage: u16) -> u16 {
    stage
}
