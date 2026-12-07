use super::{
    entities::{Board, Coord, Gravity, Shard},
    rules::{WELL_DEPTH, WELL_HEIGHT, WELL_WIDTH, shard_cells},
};

pub const MAX_CASCADE_PASSES: u8 = 8;

pub fn can_place(board: &Board, shard: Shard, gravity: Gravity) -> bool {
    let cells = shard_cells(shard, gravity);
    for (index, cell) in cells.iter().enumerate() {
        if !inside(*cell) || board.contains(*cell) || cells[..index].contains(cell) {
            return false;
        }
    }
    true
}

pub fn landing_shard(board: &Board, mut shard: Shard, gravity: Gravity) -> Shard {
    let delta = gravity.delta();
    loop {
        let next = shard.at_anchor(shard.anchor.shifted(delta));
        if !can_place(board, next, gravity) {
            return shard;
        }
        shard = next;
    }
}

pub fn move_board_with_gravity(board: &mut Board, gravity: Gravity) -> u32 {
    let mut moved = 0;
    loop {
        let mut pass_moved = false;
        for index in scan_order(gravity) {
            let Some(cell) = Board::cell_at(index) else {
                continue;
            };
            if !board.contains(cell) {
                continue;
            }
            let next = cell.shifted(gravity.delta());
            if Board::index(next).is_some() && !board.contains(next) {
                board.set(cell, false);
                board.set(next, true);
                moved += 1;
                pass_moved = true;
            }
        }
        if !pass_moved {
            return moved;
        }
    }
}

pub fn complete_layers(board: &Board, gravity: Gravity) -> Vec<i8> {
    let axis_size = match gravity.axis() {
        0 => WELL_WIDTH as i8,
        _ => WELL_DEPTH as i8,
    };
    (0..axis_size)
        .filter(|&axis| plane_is_full(board, gravity, axis))
        .collect()
}

pub fn clear_complete_layers(board: &mut Board, gravity: Gravity) -> u8 {
    let complete = complete_layers(board, gravity);
    if complete.is_empty() {
        return 0;
    }
    for axis in complete.iter().copied() {
        clear_plane(board, gravity, axis);
    }
    move_board_with_gravity(board, gravity);
    complete.len().min(u8::MAX as usize) as u8
}

pub fn resolve_cascades(board: &mut Board, gravity: Gravity) -> (u8, u32) {
    let mut layers = 0u8;
    let mut moved = 0;
    for _ in 0..MAX_CASCADE_PASSES {
        let count = clear_complete_layers(board, gravity);
        if count == 0 {
            break;
        }
        layers = layers.saturating_add(count);
        moved += move_board_with_gravity(board, gravity);
    }
    (layers, moved)
}

pub fn place_shard(board: &mut Board, shard: Shard, gravity: Gravity) -> bool {
    if !can_place(board, shard, gravity) {
        return false;
    }
    shard_cells(shard, gravity)
        .into_iter()
        .all(|cell| board.set(cell, true))
}

pub fn inside(cell: Coord) -> bool {
    Board::index(cell).is_some()
}

fn plane_is_full(board: &Board, gravity: Gravity, axis: i8) -> bool {
    match gravity.axis() {
        0 => (0..WELL_HEIGHT as i8)
            .all(|y| (0..WELL_DEPTH as i8).all(|z| board.contains(Coord::new(axis, y, z)))),
        _ => (0..WELL_HEIGHT as i8)
            .all(|y| (0..WELL_WIDTH as i8).all(|x| board.contains(Coord::new(x, y, axis)))),
    }
}

fn clear_plane(board: &mut Board, gravity: Gravity, axis: i8) {
    match gravity.axis() {
        0 => {
            for y in 0..WELL_HEIGHT as i8 {
                for z in 0..WELL_DEPTH as i8 {
                    board.set(Coord::new(axis, y, z), false);
                }
            }
        }
        _ => {
            for y in 0..WELL_HEIGHT as i8 {
                for x in 0..WELL_WIDTH as i8 {
                    board.set(Coord::new(x, y, axis), false);
                }
            }
        }
    }
}

fn scan_order(gravity: Gravity) -> Box<dyn Iterator<Item = usize>> {
    let cells = (0..super::entities::CELL_COUNT).collect::<Vec<_>>();
    if gravity.is_positive() {
        let axis = gravity.axis();
        Box::new(cells.into_iter().rev().filter(move |&index| {
            Board::cell_at(index).is_some_and(|cell| match axis {
                0 => cell.x >= 0,
                _ => cell.z >= 0,
            })
        }))
    } else {
        Box::new(cells.into_iter())
    }
}
