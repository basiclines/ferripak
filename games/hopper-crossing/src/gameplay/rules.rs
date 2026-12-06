mod active;
mod history;
mod progression;

pub use super::physics::path_is_safe;

use super::{
    entities::Direction,
    stages,
    state::{GameMode, GameState},
};

pub const HOP_TICKS: u8 = 10;
pub const INPUT_BUFFER_TICKS: u8 = 8;
pub const LANDING_GRACE_TICKS: u8 = 3;
pub const LETHAL_GRACE_TICKS: u8 = 6;
pub(crate) const PLAYER_RADIUS_Q8: i32 = 72;
pub(crate) const NEAR_MISS_Q8: i32 = 90;
pub(crate) const MAX_CHARGE_UNITS: u8 = 9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub hop: Option<Direction>,
    pub brake: bool,
    pub pause: bool,
    pub start: bool,
    pub rewind: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEventKind {
    Hop,
    Paused,
    Resumed,
    Collision,
    LifeLost,
    Respawn,
    GameOver,
    NearMiss,
    Spark,
    DeliveryAttempt,
    Delivery,
    StageClear,
    StageStart,
    SubmergeTelegraph,
    SurgeStart,
    Rewind,
    AttractFinished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
}

impl GameEvent {
    pub(crate) const fn new(kind: GameEventKind, tick: u32) -> Self {
        Self { kind, tick }
    }
}

pub fn step(state: &mut GameState, input: InputFrame) -> Vec<GameEvent> {
    step_with_camera_toggle(state, input, false)
}

/// Advances one tick and applies a camera toggle on a rising input edge.
pub fn step_with_camera_toggle(
    state: &mut GameState,
    input: InputFrame,
    camera_toggle_pressed: bool,
) -> Vec<GameEvent> {
    let mut events = Vec::new();
    if camera_toggle_pressed {
        state.camera_mode = state.camera_mode.toggled();
    }
    match state.mode {
        GameMode::Title => update_title(state, input, &mut events),
        GameMode::Attract => active::update_active(state, input, true, &mut events),
        GameMode::Playing => active::update_active(state, input, false, &mut events),
        GameMode::Paused => {
            if input.pause || input.start {
                state.mode = GameMode::Playing;
                events.push(GameEvent::new(GameEventKind::Resumed, state.tick));
            }
        }
        GameMode::StageClear => progression::update_stage_clear(state, &mut events),
        GameMode::GameOver => {
            if input.start {
                let best = state.best_score.max(state.score);
                let camera_mode = state.camera_mode;
                *state = GameState::new_title();
                state.best_score = best;
                state.camera_mode = camera_mode;
            }
        }
    }
    events
}

fn update_title(state: &mut GameState, input: InputFrame, events: &mut Vec<GameEvent>) {
    if input.start {
        let best = state.best_score;
        let camera_mode = state.camera_mode;
        *state = GameState::new();
        state.best_score = best;
        state.camera_mode = camera_mode;
        return;
    }
    state.run.timer_ticks = state.run.timer_ticks.saturating_sub(1);
    if state.run.timer_ticks == 0 {
        state.mode = GameMode::Attract;
        state.run.stage_seed = super::state::ATTRACT_SEED;
        state.run.stage_clear_ticks = 0;
        state.run.timer_ticks = super::state::STAGE_TICKS as u16;
        stages::initialize(state);
        state.courier.rewind_charges = MAX_CHARGE_UNITS;
        events.push(GameEvent::new(GameEventKind::StageStart, state.tick));
    }
}
