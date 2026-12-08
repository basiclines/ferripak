use super::{
    entities::{Direction, Position, UNITS_PER_TILE},
    stages::{Board, nearest_tile},
};

pub const TURN_BUFFER_TICKS: u8 = 12;
pub const TURN_SNAP_UNITS: i32 = 480;
pub const COLLISION_GRACE_TICKS: u8 = 90;
pub const WARDEN_RECOIL_TICKS: u8 = 30;

pub fn can_move(board: &Board, position: Position, direction: Direction) -> bool {
    let nearest = nearest_tile(position);
    if (position.x - nearest.x).abs() > TURN_SNAP_UNITS
        || (position.y - nearest.y).abs() > TURN_SNAP_UNITS
    {
        return aligned_axis(position, direction);
    }
    let (x, y) = nearest.tile_xy();
    let (dx, dy) = direction.delta();
    !board.is_wall(x + dx, y + dy)
}

pub fn move_position(
    board: &Board,
    position: Position,
    direction: Direction,
    speed: i32,
) -> Position {
    let nearest = nearest_tile(position);
    let (x, y) = nearest.tile_xy();
    let (dx, dy) = direction.delta();
    if board.is_wall(x, y) {
        return position;
    }
    if board.is_wall(x + dx, y + dy) {
        return nearest;
    }
    let candidate = Position::new(position.x + dx * speed, position.y + dy * speed);
    let (new_x, new_y) = nearest_tile(candidate).tile_xy();
    if board.is_wall(new_x, new_y) {
        return nearest;
    }
    candidate
}

pub fn within_tiles(a: Position, b: Position, tiles: i32) -> bool {
    let radius = i64::from(tiles * UNITS_PER_TILE);
    a.distance_squared(b) <= radius * radius
}

pub fn distance_within(a: Position, b: Position, radius: i32) -> bool {
    let radius_squared = i64::from(radius) * i64::from(radius);
    a.distance_squared(b) <= radius_squared
}

fn aligned_axis(position: Position, direction: Direction) -> bool {
    match direction {
        Direction::North | Direction::South => {
            position.x.rem_euclid(UNITS_PER_TILE) <= TURN_SNAP_UNITS
                || position.x.rem_euclid(UNITS_PER_TILE) >= UNITS_PER_TILE - TURN_SNAP_UNITS
        }
        Direction::East | Direction::West => {
            position.y.rem_euclid(UNITS_PER_TILE) <= TURN_SNAP_UNITS
                || position.y.rem_euclid(UNITS_PER_TILE) >= UNITS_PER_TILE - TURN_SNAP_UNITS
        }
    }
}
