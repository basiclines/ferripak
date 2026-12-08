use super::entities::Direction;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractDriver {
    tick: u32,
}

impl AttractDriver {
    pub fn next_direction(&mut self) -> Direction {
        let direction = match (self.tick / 60) % 4 {
            0 => Direction::East,
            1 => Direction::South,
            2 => Direction::West,
            _ => Direction::North,
        };
        self.tick = self.tick.wrapping_add(1);
        direction
    }

    pub const fn tick(&self) -> u32 {
        self.tick
    }
}
