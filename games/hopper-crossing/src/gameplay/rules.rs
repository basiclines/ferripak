use super::{
    Direction,
    state::{GameMode, GameState},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub hop: Option<Direction>,
    pub brake: bool,
    pub pause: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEventKind {
    Hop,
    Paused,
    Resumed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
}

pub fn step(state: &mut GameState, input: InputFrame) -> Vec<GameEvent> {
    if input.pause {
        state.mode = match state.mode {
            GameMode::Playing => GameMode::Paused,
            GameMode::Paused => GameMode::Playing,
            mode => mode,
        };
        let kind = match state.mode {
            GameMode::Paused => GameEventKind::Paused,
            GameMode::Playing => GameEventKind::Resumed,
            _ => return Vec::new(),
        };
        return vec![GameEvent {
            kind,
            tick: state.tick,
        }];
    }

    if state.mode != GameMode::Playing {
        return Vec::new();
    }

    state.tick = state.tick.saturating_add(1);
    state.stage_ticks = state
        .stage_ticks
        .saturating_add(1)
        .min(super::state::STAGE_TICKS);

    input
        .hop
        .map(|direction| {
            state.courier.position = state.courier.position.translated(direction);
            GameEvent {
                kind: GameEventKind::Hop,
                tick: state.tick,
            }
        })
        .into_iter()
        .collect()
}
