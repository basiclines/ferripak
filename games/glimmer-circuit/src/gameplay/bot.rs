use super::{
    entities::{Direction, Position, UNITS_PER_TILE},
    rules::InputFrame,
    stages::{self, DEW_LIGHTS_PER_WAVE, shortest_direction},
    state::{GameMode, GameState},
};

pub const ATTRACT_TICKS: u32 = 1_800;
pub const ATTRACT_SEED: u32 = 0x474c_4301;

pub fn next_input(state: &GameState) -> InputFrame {
    if state.run.mode != GameMode::Attract {
        return InputFrame::default();
    }

    let player_tile = stages::nearest_tile(state.player.position);
    if collected(state, 9)
        && player_tile == Position::tile(19, 19)
        && state.objectives.gate.charge < 3
    {
        return InputFrame {
            direction: Some(Direction::East),
            place_ribbon: state.objectives.ribbon.is_none()
                && state.player.heading == Direction::East,
            ..InputFrame::default()
        };
    }
    if state.collected_count() == DEW_LIGHTS_PER_WAVE as u8
        && state.objectives.gate.charge >= 3
        && near_gate(state)
    {
        return InputFrame {
            open_gate: true,
            ..InputFrame::default()
        };
    }

    let target = next_target(state);
    let target = target.unwrap_or(state.objectives.gate_position);
    let direction = shortest_direction(&state.world.board, player_tile, target, 0);
    InputFrame {
        direction,
        open_gate: state.collected_count() == DEW_LIGHTS_PER_WAVE as u8
            && state.objectives.gate.charge >= 3
            && near_gate(state),
        ..InputFrame::default()
    }
}

fn next_target(state: &GameState) -> Option<Position> {
    state
        .objectives
        .lights
        .iter()
        .enumerate()
        .find(|(index, light)| !collected(state, *index) && !light.collected)
        .map(|(_, light)| light.position)
}

fn collected(state: &GameState, index: usize) -> bool {
    state.objectives.collected_mask & (1_u64 << index) != 0
}

fn near_gate(state: &GameState) -> bool {
    state
        .player
        .position
        .distance_squared(state.objectives.gate_position)
        <= i64::from(UNITS_PER_TILE).pow(2)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttractDriver {
    tick: u32,
}

impl AttractDriver {
    pub fn next_input(&mut self, state: &GameState) -> InputFrame {
        self.tick = self.tick.wrapping_add(1) % ATTRACT_TICKS;
        next_input(state)
    }

    pub const fn tick(&self) -> u32 {
        self.tick
    }
}
