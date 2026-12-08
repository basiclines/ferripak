use super::{
    entities::Direction,
    state::{GameMode, GameState},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub direction: Option<Direction>,
    pub start: bool,
    pub place_ribbon: bool,
    pub open_gate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEventKind {
    RunStarted,
    TickAdvanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
}

pub fn step(state: &mut GameState, input: InputFrame) -> Vec<GameEvent> {
    if state.mode == GameMode::Title && input.start {
        state.mode = GameMode::Playing;
        return vec![GameEvent {
            kind: GameEventKind::RunStarted,
            tick: state.elapsed_ticks,
        }];
    }

    if state.mode != GameMode::Playing {
        return Vec::new();
    }

    if let Some(direction) = input.direction {
        state.player_heading = direction;
    }
    state.elapsed_ticks = state.elapsed_ticks.saturating_add(1);
    vec![GameEvent {
        kind: GameEventKind::TickAdvanced,
        tick: state.elapsed_ticks,
    }]
}
