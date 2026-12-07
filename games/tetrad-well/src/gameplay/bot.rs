use super::{
    entities::{
        Coord, GameMode, GameSnapshot, Gravity, INPUT_HARD_DROP, INPUT_MOVE_NEG_U,
        INPUT_MOVE_NEG_V, INPUT_MOVE_POS_U, INPUT_MOVE_POS_V, INPUT_ROTATE_GRAVITY,
        INPUT_ROTATE_SHARD, INPUT_SHOCKWAVE, INPUT_START, InputFrame, Shard,
    },
    physics::{can_place, clear_complete_layers, landing_shard, place_shard},
    rules::shard_cells,
    state::Gameplay,
};

const RELEASE_MASK: u16 =
    INPUT_MOVE_NEG_U | INPUT_MOVE_POS_U | INPUT_MOVE_NEG_V | INPUT_MOVE_POS_V | INPUT_ROTATE_SHARD;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractBot {
    seed: u32,
    ticks: u64,
}

impl AttractBot {
    pub const fn new(seed: u32) -> Self {
        Self { seed, ticks: 0 }
    }

    pub const fn seed(&self) -> u32 {
        self.seed
    }

    pub const fn ticks(&self) -> u64 {
        self.ticks
    }

    pub fn tick(&mut self, game: &mut Gameplay) -> GameSnapshot {
        game.bot.active = true;
        let input = input_for_seed(game, self.seed);
        let snapshot = game.tick_with_input(input);
        self.ticks = self.ticks.saturating_add(1);
        snapshot
    }
}

#[derive(Clone, Copy, Debug)]
struct Target {
    orientation: u8,
    anchor: Coord,
    score: i32,
    tie_break: u32,
}

pub(crate) fn input_for(game: &mut Gameplay) -> InputFrame {
    let seed = game.bot.rng_state;
    input_for_seed(game, seed)
}

fn input_for_seed(game: &mut Gameplay, seed: u32) -> InputFrame {
    if matches!(game.run.mode, GameMode::GameOver | GameMode::Title) {
        return button(INPUT_START);
    }
    if game.run.mode != GameMode::Playing {
        return InputFrame::default();
    }
    if game.progression.charge >= 4 && game.queue.bag_cursor % 7 == 0 {
        return edge_or_release(game, INPUT_SHOCKWAVE);
    }
    if game.timing.rotation_cooldown == 0 && game.run.frame % 480 == 3 {
        return edge_or_release(game, INPUT_ROTATE_GRAVITY);
    }

    let Some(active) = game.well.active else {
        return InputFrame::default();
    };
    let target = match game.bot.target {
        Some(shard) => Target {
            orientation: shard.orientation,
            anchor: shard.anchor,
            score: 0,
            tie_break: 0,
        },
        None => {
            let Some(target) = choose_target(game, active, seed) else {
                return edge_or_release(game, INPUT_HARD_DROP);
            };
            game.bot.target = Some(Shard {
                orientation: target.orientation,
                anchor: target.anchor,
                ..active
            });
            target
        }
    };
    if target.score == i32::MIN {
        return edge_or_release(game, INPUT_HARD_DROP);
    }
    if active.orientation != target.orientation {
        return edge_or_release(game, INPUT_ROTATE_SHARD);
    }
    if active.anchor.y != target.anchor.y {
        let mask = if active.anchor.y < target.anchor.y {
            INPUT_MOVE_POS_U
        } else {
            INPUT_MOVE_NEG_U
        };
        return edge_or_release(game, mask);
    }
    let current_v = match game.well.gravity.axis() {
        0 => active.anchor.z,
        _ => active.anchor.x,
    };
    let target_v = match game.well.gravity.axis() {
        0 => target.anchor.z,
        _ => target.anchor.x,
    };
    if current_v != target_v {
        let mask = if current_v < target_v {
            INPUT_MOVE_POS_V
        } else {
            INPUT_MOVE_NEG_V
        };
        return edge_or_release(game, mask);
    }
    edge_or_release(game, INPUT_HARD_DROP)
}

fn choose_target(game: &Gameplay, piece: Shard, seed: u32) -> Option<Target> {
    let axis = game.well.gravity.axis();
    let boundary = match game.well.gravity {
        Gravity::PositiveX | Gravity::PositiveZ => 7,
        Gravity::NegativeX | Gravity::NegativeZ => 0,
    };
    let frontier_count = frontier_occupancy(game);
    let next_piece = following_piece(game);
    let mut best = None;
    for orientation in 0..4 {
        for y in 0..16 {
            for lateral in 0..8 {
                let anchor = if axis == 0 {
                    Coord::new(boundary, y, lateral)
                } else {
                    Coord::new(lateral, y, boundary)
                };
                let candidate = Shard {
                    anchor,
                    orientation,
                    ..piece
                };
                if !can_place(&game.well.board, candidate, game.well.gravity) {
                    continue;
                }
                let cells = shard_cells(candidate, game.well.gravity);
                let mut score = placement_score(game, &cells);
                if frontier_count >= 48 {
                    let mut projected = game.well.board;
                    if !place_shard(&mut projected, candidate, game.well.gravity) {
                        continue;
                    }
                    if frontier_count + 4 == 128 {
                        clear_complete_layers(&mut projected, game.well.gravity);
                    }
                    if let Some(next) = next_piece {
                        if !frontier_has_placement(&projected, next, game.well.gravity) {
                            score -= 20_000;
                        }
                    }
                }
                let tie_break = seed
                    ^ u32::from(orientation).wrapping_mul(0x9E37_79B9)
                    ^ (y as u32).wrapping_mul(0x85EB_CA6B)
                    ^ (lateral as u32).wrapping_mul(0xC2B2_AE35);
                let current = Target {
                    orientation,
                    anchor,
                    score,
                    tie_break,
                };
                if best.is_none_or(|old: Target| {
                    current.score > old.score
                        || current.score == old.score && current.tie_break < old.tie_break
                }) {
                    best = Some(current);
                }
            }
        }
    }
    best.or_else(|| {
        let landing = landing_shard(&game.well.board, piece, game.well.gravity);
        Some(Target {
            orientation: landing.orientation,
            anchor: landing.anchor,
            score: i32::MIN,
            tie_break: 0,
        })
    })
}

fn following_piece(game: &Gameplay) -> Option<Shard> {
    if let Some(piece) = game.queue.bag.get(game.queue.bag_cursor as usize) {
        return Some(*piece);
    }
    Some(super::stages::shuffled_bag(game.queue.rng_state).0[0])
}

fn frontier_occupancy(game: &Gameplay) -> u32 {
    let boundary = match game.well.gravity {
        Gravity::PositiveX | Gravity::PositiveZ => 7,
        Gravity::NegativeX | Gravity::NegativeZ => 0,
    };
    (0..16)
        .flat_map(|y| (0..8).map(move |lateral| (y, lateral)))
        .filter(|(y, lateral)| {
            if game.well.gravity.axis() == 0 {
                game.well.board.contains(Coord::new(boundary, *y, *lateral))
            } else {
                game.well.board.contains(Coord::new(*lateral, *y, boundary))
            }
        })
        .count() as u32
}

fn frontier_has_placement(board: &super::entities::Board, piece: Shard, gravity: Gravity) -> bool {
    let boundary = match gravity {
        Gravity::PositiveX | Gravity::PositiveZ => 7,
        Gravity::NegativeX | Gravity::NegativeZ => 0,
    };
    (0..4).any(|orientation| {
        (0..16).any(|y| {
            (0..8).any(|lateral| {
                let anchor = if gravity.axis() == 0 {
                    Coord::new(boundary, y, lateral)
                } else {
                    Coord::new(lateral, y, boundary)
                };
                can_place(
                    board,
                    Shard {
                        anchor,
                        orientation,
                        ..piece
                    },
                    gravity,
                )
            })
        })
    })
}

fn placement_score(game: &Gameplay, cells: &[Coord; 4]) -> i32 {
    let mut row_add = [0i8; 16];
    let mut column_add = [0i8; 8];
    for cell in cells {
        row_add[cell.y as usize] += 1;
        let column = if game.well.gravity.axis() == 0 {
            cell.z
        } else {
            cell.x
        };
        column_add[column as usize] += 1;
    }
    let mut score = 0;
    for (row, addition) in row_add.iter().copied().enumerate() {
        if addition == 0 {
            continue;
        }
        let filled = (0..8)
            .filter(|&column| plane_cell(game, row as i8, column as i8))
            .count() as i32;
        let after = filled + i32::from(addition);
        score += after * after - filled * filled;
        if after == 8 {
            score += 240;
        }
    }
    for (column, addition) in column_add.iter().copied().enumerate() {
        if addition == 0 {
            continue;
        }
        let filled = (0..16)
            .filter(|&row| plane_cell(game, row as i8, column as i8))
            .count() as i32;
        let after = filled + i32::from(addition);
        score += (after * after - filled * filled) / 2;
        if after == 16 {
            score += 320;
        }
    }
    score + adjacent_cells(game, cells) * 3 + completed_blocks(game, cells) * 16
        - hole_penalty(game, cells)
}

fn hole_penalty(game: &Gameplay, cells: &[Coord; 4]) -> i32 {
    let mut empty = [false; 128];
    for y in 0..16 {
        for lateral in 0..8 {
            let occupied = plane_cell(game, y, lateral)
                || cells.iter().any(|cell| {
                    cell.y == y
                        && if game.well.gravity.axis() == 0 {
                            cell.z == lateral
                        } else {
                            cell.x == lateral
                        }
                });
            empty[y as usize * 8 + lateral as usize] = !occupied;
        }
    }

    let mut visited = [false; 128];
    let mut penalty = 0;
    for start in 0..128 {
        if !empty[start] || visited[start] {
            continue;
        }
        let mut stack = [0usize; 128];
        let mut stack_len = 1;
        let mut component_size = 0;
        stack[0] = start;
        visited[start] = true;
        while stack_len > 0 {
            stack_len -= 1;
            let index = stack[stack_len];
            component_size += 1;
            let row = index / 8;
            let column = index % 8;
            for neighbor in [
                (row > 0).then(|| index - 8),
                (row < 15).then(|| index + 8),
                (column > 0).then(|| index - 1),
                (column < 7).then(|| index + 1),
            ]
            .into_iter()
            .flatten()
            {
                if empty[neighbor] && !visited[neighbor] {
                    visited[neighbor] = true;
                    stack[stack_len] = neighbor;
                    stack_len += 1;
                }
            }
        }
        let remainder = component_size % 4;
        if remainder != 0 {
            penalty += (4 - remainder) as i32 * 240;
        }
        if component_size < 4 {
            penalty += 480;
        }
    }
    penalty
}

fn plane_cell(game: &Gameplay, row: i8, column: i8) -> bool {
    match (game.well.gravity.axis(), game.well.gravity.is_positive()) {
        (0, true) => game.well.board.contains(Coord::new(7, row, column)),
        (0, false) => game.well.board.contains(Coord::new(0, row, column)),
        (_, true) => game.well.board.contains(Coord::new(column, row, 7)),
        (_, false) => game.well.board.contains(Coord::new(column, row, 0)),
    }
}

fn adjacent_cells(game: &Gameplay, cells: &[Coord; 4]) -> i32 {
    cells
        .iter()
        .map(|cell| {
            let neighbors = [
                Coord::new(cell.x - 1, cell.y, cell.z),
                Coord::new(cell.x + 1, cell.y, cell.z),
                Coord::new(cell.x, cell.y - 1, cell.z),
                Coord::new(cell.x, cell.y + 1, cell.z),
                Coord::new(cell.x, cell.y, cell.z - 1),
                Coord::new(cell.x, cell.y, cell.z + 1),
            ];
            neighbors
                .iter()
                .filter(|neighbor| game.well.board.contains(**neighbor))
                .count() as i32
        })
        .sum()
}

fn completed_blocks(game: &Gameplay, cells: &[Coord; 4]) -> i32 {
    let mut completed = 0;
    for y in 0..15 {
        for v in 0..7 {
            let block = [
                plane_point(game, y, v),
                plane_point(game, y + 1, v),
                plane_point(game, y, v + 1),
                plane_point(game, y + 1, v + 1),
            ];
            if block
                .iter()
                .all(|point| game.well.board.contains(*point) || cells.contains(point))
            {
                completed += 1;
            }
        }
    }
    completed
}

fn plane_point(game: &Gameplay, y: i8, lateral: i8) -> Coord {
    match (game.well.gravity.axis(), game.well.gravity.is_positive()) {
        (0, true) => Coord::new(7, y, lateral),
        (0, false) => Coord::new(0, y, lateral),
        (_, true) => Coord::new(lateral, y, 7),
        (_, false) => Coord::new(lateral, y, 0),
    }
}

fn edge_or_release(game: &Gameplay, mask: u16) -> InputFrame {
    if game.timing.previous_buttons & (mask | RELEASE_MASK) != 0 {
        InputFrame::default()
    } else {
        button(mask)
    }
}

const fn button(mask: u16) -> InputFrame {
    InputFrame { buttons: mask }
}
