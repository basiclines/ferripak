use crate::gameplay::{GameEvent, GameMode, GameSnapshot, GameState, InputFrame, physics};

pub fn step(state: &mut GameState, input: InputFrame) -> GameSnapshot {
    state.tick = state.tick.saturating_add(1);
    state.arena.wave_tick = state.arena.wave_tick.saturating_add(1);
    if input.pause {
        if state.mode == GameMode::Paused {
            state.mode = state.pause_return_mode;
        } else {
            state.pause_return_mode = state.mode;
            state.mode = GameMode::Paused;
        }
    }
    physics::apply_controls(&mut state.skiff, input);
    let mut events = Vec::new();
    if input.fire {
        events.push(GameEvent::PulseFired);
    }
    GameSnapshot {
        tick: state.tick,
        mode: state.mode,
        score: state.score,
        wave: state.wave,
        skiff: state.skiff.clone(),
        events,
    }
}
