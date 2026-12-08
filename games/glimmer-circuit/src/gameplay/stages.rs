use super::entities::{Direction, Position, UNITS_PER_TILE};

pub const BOARD_COLUMNS: usize = 23;
pub const BOARD_ROWS: usize = 21;
pub const BOARD_CELLS: usize = BOARD_COLUMNS * BOARD_ROWS;
pub const SIMULATION_HZ: u32 = 60;
pub const WAVE_TICKS: u32 = 45 * SIMULATION_HZ;
pub const DEW_LIGHTS_PER_WAVE: usize = 12;
pub const MAX_HUNTERS: usize = 4;
pub const BASE_SEED: u32 = 0x474c_4301;

const DIRECTIONS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

const LIGHT_TILES: [(i32, i32); DEW_LIGHTS_PER_WAVE] = [
    (3, 1),
    (7, 1),
    (11, 1),
    (15, 1),
    (19, 1),
    (21, 3),
    (21, 7),
    (21, 11),
    (21, 15),
    (19, 19),
    (11, 19),
    (3, 19),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageSeed(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveSeed(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    walls: [bool; BOARD_CELLS],
}

impl Board {
    pub fn generated(seed: WaveSeed) -> Self {
        let mut walls = [false; BOARD_CELLS];
        let mut random = seed.0.max(1);
        for y in 0..BOARD_ROWS {
            for x in 0..BOARD_COLUMNS {
                let edge = x == 0 || y == 0 || x + 1 == BOARD_COLUMNS || y + 1 == BOARD_ROWS;
                let isolated_block = x % 2 == 0 && y % 2 == 0;
                random = next_random(random);
                walls[y * BOARD_COLUMNS + x] =
                    edge || (isolated_block && random & 0b11 == 0 && x > 2 && y > 2);
            }
        }
        Self { walls }
    }

    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        let Some(index) = board_index(x, y) else {
            return true;
        };
        self.walls[index]
    }
}

pub const fn stage_seed(base_seed: u32, stage: u8) -> StageSeed {
    StageSeed(base_seed ^ (stage as u32).wrapping_mul(0x9e37_79b9))
}

pub const fn wave_seed(stage: StageSeed, wave: u8) -> WaveSeed {
    WaveSeed(stage.0 ^ (wave as u32).wrapping_mul(0x85eb_ca6b))
}

pub fn light_positions(_seed: WaveSeed) -> [Position; DEW_LIGHTS_PER_WAVE] {
    core::array::from_fn(|index| {
        let (x, y) = LIGHT_TILES[index];
        Position::tile(x, y)
    })
}

pub const fn hunter_count(stage: u8) -> usize {
    let count = 2 + (stage.saturating_sub(1) / 2) as usize;
    if count > MAX_HUNTERS {
        MAX_HUNTERS
    } else {
        count
    }
}

pub const fn gate_position(_seed: WaveSeed) -> Position {
    Position::tile(21, 19)
}

pub fn shortest_direction(
    board: &Board,
    from: Position,
    to: Position,
    rotation: usize,
) -> Option<Direction> {
    let (start_x, start_y) = from.tile_xy();
    let (goal_x, goal_y) = to.tile_xy();
    let start = board_index(start_x, start_y)?;
    let goal = board_index(goal_x, goal_y)?;
    if start == goal {
        return None;
    }

    let mut queue = [0usize; BOARD_CELLS];
    let mut first_step = [None; BOARD_CELLS];
    let mut seen = [false; BOARD_CELLS];
    let (mut head, mut tail) = (0, 0);
    queue[tail] = start;
    tail += 1;
    seen[start] = true;

    while head < tail {
        let current = queue[head];
        head += 1;
        let x = (current % BOARD_COLUMNS) as i32;
        let y = (current / BOARD_COLUMNS) as i32;
        for offset in 0..DIRECTIONS.len() {
            let direction = DIRECTIONS[(offset + rotation) % DIRECTIONS.len()];
            let (dx, dy) = direction.delta();
            let Some(next) = board_index(x + dx, y + dy) else {
                continue;
            };
            if seen[next] || board.is_wall(x + dx, y + dy) {
                continue;
            }
            seen[next] = true;
            first_step[next] = Some(if current == start {
                direction
            } else {
                first_step[current]?
            });
            if next == goal {
                return first_step[next];
            }
            queue[tail] = next;
            tail += 1;
        }
    }
    None
}

pub fn nearest_tile(position: Position) -> Position {
    let round = |value: i32| {
        let unit = value.div_euclid(UNITS_PER_TILE);
        let remainder = value.rem_euclid(UNITS_PER_TILE);
        unit + i32::from(remainder >= UNITS_PER_TILE / 2)
    };
    Position::tile(round(position.x), round(position.y))
}

fn board_index(x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= BOARD_COLUMNS as i32 || y >= BOARD_ROWS as i32 {
        None
    } else {
        Some(y as usize * BOARD_COLUMNS + x as usize)
    }
}

fn next_random(state: u32) -> u32 {
    let mut value = state;
    value ^= value << 13;
    value ^= value >> 17;
    value ^ (value << 5)
}
