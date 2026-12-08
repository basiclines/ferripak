use super::{
    entities::{Direction, PLAYER_STEP},
    physics::{self, TURN_BUFFER_TICKS, TURN_SNAP_UNITS},
    stages::{self, WAVE_TICKS},
    state::{GameMode, GameState},
};

mod enemies;
mod objectives;

const START: u16 = 1 << 0;
const CONFIRM: u16 = 1 << 1;
const RIBBON: u16 = 1 << 2;
const LONG_RIBBON: u16 = 1 << 3;
const SHORT_RIBBON: u16 = 1 << 4;
const CAMERA: u16 = 1 << 5;
const HELD_DIRECTION_MASK: u16 = 0b111 << 6;
const LONG_PATTERN: u16 = 1 << 9;
pub(super) const PICKUP_COMBO_TICKS: u16 = 120;
pub(super) const RIBBON_TICKS: u16 = 150;
pub(super) const INTER_WAVE_TICKS: u16 = 90;
pub(super) const STAGE_CLEAR_TICKS: u16 = 180;
pub(super) const MAX_COMBO: u8 = 4;
pub(super) const MAX_RIBBON_CHARGES: u8 = 3;
pub(super) const INTERMISSION_TIMER_BASE: u16 = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub direction: Option<Direction>,
    pub start: bool,
    pub open_gate: bool,
    pub place_ribbon: bool,
    pub long_ribbon: bool,
    pub short_ribbon: bool,
    pub toggle_camera: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEventKind {
    RunStarted,
    AttractStarted,
    AttractLooped,
    TickAdvanced,
    PlayerMoved,
    DewCollected,
    ComboChanged,
    RibbonPlaced,
    RibbonExpired,
    HunterRedirected,
    GateCharged,
    GateOpened,
    WaveCleared,
    WaveStarted,
    StageCleared,
    StageStarted,
    NearMiss,
    Hit,
    Respawned,
    GameOver,
    Paused,
    Resumed,
    WardenTelegraph,
    WardenPlateDisabled,
    WardenDefeated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
    pub entity: u8,
    pub value: u32,
}

impl GameEvent {
    const fn new(kind: GameEventKind, tick: u32, entity: u8, value: u32) -> Self {
        Self {
            kind,
            tick,
            entity,
            value,
        }
    }
}

pub fn step(state: &mut GameState, input: InputFrame) -> Vec<GameEvent> {
    let mut events = Vec::new();
    let input_mask = input_mask(input);
    let start_edge = pressed(state.held_mask, input_mask, START);
    let confirm_edge = pressed(state.held_mask, input_mask, CONFIRM);
    let ribbon_edge = pressed(state.held_mask, input_mask, RIBBON);
    let long_edge = pressed(state.held_mask, input_mask, LONG_RIBBON);
    let short_edge = pressed(state.held_mask, input_mask, SHORT_RIBBON);
    let camera_edge = pressed(state.held_mask, input_mask, CAMERA);
    let previous_direction = direction_from_mask(state.held_mask);
    state.held_mask = (input_mask & 0x003f)
        | encode_held_direction(input.direction)
        | (state.held_mask & LONG_PATTERN);
    if long_edge {
        state.ribbon_pattern_long = true;
    } else if short_edge {
        state.ribbon_pattern_long = false;
    }
    if state.ribbon_pattern_long {
        state.held_mask |= LONG_PATTERN;
    }
    let actions = LiveActions {
        ribbon_edge,
        camera_edge,
        confirm_edge,
        previous_direction,
    };

    match state.mode {
        GameMode::Title => {
            let start = start_edge || confirm_edge;
            title_tick(state, start, &mut events);
            if start {
                state.held_mask = (input_mask & 0x003f) | encode_held_direction(input.direction);
            }
        }
        GameMode::Attract => {
            if start_edge || (confirm_edge && !objectives::can_open_gate(state)) {
                state.start_run();
                state.held_mask = (input_mask & 0x003f) | encode_held_direction(input.direction);
                push(&mut events, GameEventKind::RunStarted, state, 0, 0);
            } else {
                live_tick(state, input, actions, true, &mut events);
            }
        }
        GameMode::Playing => {
            if start_edge {
                state.resume_mode = GameMode::Playing;
                state.mode = GameMode::Paused;
                push(&mut events, GameEventKind::Paused, state, 0, 0);
            } else {
                live_tick(state, input, actions, false, &mut events);
            }
        }
        GameMode::StageClear => stage_clear_tick(state, start_edge, &mut events),
        GameMode::Paused => {
            if start_edge {
                state.mode = state.resume_mode;
                push(&mut events, GameEventKind::Resumed, state, 0, 0);
            }
        }
        GameMode::GameOver => {
            if start_edge {
                state.mode = GameMode::Title;
                state.mode_timer = 0;
            } else if confirm_edge {
                state.start_run();
                state.held_mask = (input_mask & 0x003f)
                    | encode_held_direction(input.direction)
                    | (state.held_mask & LONG_PATTERN);
                push(&mut events, GameEventKind::RunStarted, state, 0, 0);
            }
        }
    }
    events
}

#[derive(Clone, Copy)]
struct LiveActions {
    ribbon_edge: bool,
    camera_edge: bool,
    confirm_edge: bool,
    previous_direction: Option<Direction>,
}

fn title_tick(state: &mut GameState, start: bool, events: &mut Vec<GameEvent>) {
    if start {
        state.start_run();
        push(events, GameEventKind::RunStarted, state, 0, 0);
    } else {
        state.mode_timer = state.mode_timer.saturating_add(1);
        if state.mode_timer >= 900 {
            state.mode = GameMode::Attract;
            state.elapsed_ticks = 0;
            state.mode_timer = 0;
            state.stage = 1;
            state.wave = 1;
            state.initialize_wave();
            state.mode = GameMode::Attract;
            push(events, GameEventKind::AttractStarted, state, 0, 0);
        }
    }
}

fn stage_clear_tick(state: &mut GameState, start: bool, events: &mut Vec<GameEvent>) {
    if start {
        state.resume_mode = GameMode::StageClear;
        state.mode = GameMode::Paused;
        push(events, GameEventKind::Paused, state, 0, 0);
        return;
    }
    state.elapsed_ticks = state.elapsed_ticks.saturating_add(1);
    state.mode_timer = state.mode_timer.saturating_sub(1);
    if state.mode_timer == 0 {
        state.stage = state.stage.saturating_add(1);
        state.furthest_stage = state.furthest_stage.max(state.stage);
        state.wave = 1;
        state.initialize_wave();
        state.mode = GameMode::Playing;
        push(
            events,
            GameEventKind::StageStarted,
            state,
            0,
            u32::from(state.stage),
        );
    }
}

fn live_tick(
    state: &mut GameState,
    input: InputFrame,
    actions: LiveActions,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    state.elapsed_ticks = state.elapsed_ticks.saturating_add(1);
    if !attract && actions.camera_edge {
        state.camera_mode = match state.camera_mode {
            super::state::CameraMode::Overhead => super::state::CameraMode::Chase,
            super::state::CameraMode::Chase => super::state::CameraMode::Overhead,
        };
    }

    if state.mode == GameMode::Playing
        && state.gate.open
        && state.mode_timer >= INTERMISSION_TIMER_BASE
    {
        state.mode_timer -= 1;
        if state.mode_timer == INTERMISSION_TIMER_BASE {
            state.wave = state.wave.saturating_add(1);
            state.initialize_wave();
            push(
                events,
                GameEventKind::WaveStarted,
                state,
                0,
                u32::from(state.wave),
            );
        }
        push(events, GameEventKind::TickAdvanced, state, 0, 0);
        return;
    }

    if !attract {
        objectives::update_combo_timer(state);
    }
    if let Some(direction) = input.direction {
        if actions.previous_direction != Some(direction) {
            state.buffered_direction = Some(direction);
            state.buffer_age = 0;
        } else if state.buffered_direction.is_some() {
            age_turn_buffer(state);
        }
    } else if state.buffered_direction.is_some() {
        age_turn_buffer(state);
    }

    apply_buffered_turn(state);
    let old_position = state.player_position;
    let speed = PLAYER_STEP + i32::from(state.stage.saturating_sub(1).min(10)) * 10;
    state.player_position = physics::move_position(
        &state.board,
        state.player_position,
        state.player_heading,
        speed,
    );
    if old_position != state.player_position {
        push(events, GameEventKind::PlayerMoved, state, 0, 0);
    }

    if actions.ribbon_edge {
        objectives::place_ribbon(state, state.ribbon_pattern_long, events);
    }
    if actions.confirm_edge {
        objectives::open_gate(state, events, attract);
    }
    if state.mode == GameMode::Playing || attract {
        objectives::collect_lights(state, attract, events);
    }
    if state.mode == GameMode::StageClear {
        push(events, GameEventKind::TickAdvanced, state, 0, 0);
        return;
    }

    enemies::update_warden(state, events);
    enemies::update_hunters(state, events);
    enemies::check_contacts(state, attract, events);
    enemies::tick_ribbon(state, events);

    if !attract && state.mode == GameMode::Playing {
        if state.wave_ticks_remaining > 0 {
            state.wave_ticks_remaining -= 1;
        }
        if state.wave_ticks_remaining == 0 {
            enemies::lose_heart(state, events);
            if state.mode == GameMode::Playing {
                state.wave_ticks_remaining = WAVE_TICKS;
            }
        }
    }

    if attract && state.mode == GameMode::Attract && state.elapsed_ticks >= 1_800 {
        state.elapsed_ticks = 0;
        state.stage = 1;
        state.wave = 1;
        state.initialize_wave();
        state.mode = GameMode::Attract;
        push(events, GameEventKind::AttractLooped, state, 0, 0);
    }
    push(events, GameEventKind::TickAdvanced, state, 0, 0);
}

fn age_turn_buffer(state: &mut GameState) {
    state.buffer_age = state.buffer_age.saturating_add(1);
    if state.buffer_age > TURN_BUFFER_TICKS {
        state.buffered_direction = None;
        state.buffer_age = 0;
    }
}

fn encode_held_direction(direction: Option<Direction>) -> u16 {
    direction.map_or(0, |direction| (direction as u16 + 1) << 6)
}

fn direction_from_mask(mask: u16) -> Option<Direction> {
    let value = ((mask & HELD_DIRECTION_MASK) >> 6) as u8;
    value.checked_sub(1).and_then(Direction::from_byte)
}

fn apply_buffered_turn(state: &mut GameState) {
    let Some(direction) = state.buffered_direction else {
        return;
    };
    if direction == state.player_heading {
        state.buffered_direction = None;
        state.buffer_age = 0;
        return;
    }
    let nearest = stages::nearest_tile(state.player_position);
    if (state.player_position.x - nearest.x).abs() > TURN_SNAP_UNITS
        || (state.player_position.y - nearest.y).abs() > TURN_SNAP_UNITS
        || !physics::can_move(&state.board, nearest, direction)
    {
        return;
    }
    state.player_position = nearest;
    state.player_heading = direction;
    state.buffered_direction = None;
    state.buffer_age = 0;
}

fn input_mask(input: InputFrame) -> u16 {
    u16::from(input.start) * START
        | u16::from(input.open_gate) * CONFIRM
        | u16::from(input.place_ribbon) * RIBBON
        | u16::from(input.long_ribbon) * LONG_RIBBON
        | u16::from(input.short_ribbon) * SHORT_RIBBON
        | u16::from(input.toggle_camera) * CAMERA
}

fn pressed(previous: u16, current: u16, bit: u16) -> bool {
    current & bit != 0 && previous & bit == 0
}

fn push(
    events: &mut Vec<GameEvent>,
    kind: GameEventKind,
    state: &GameState,
    entity: u8,
    value: u32,
) {
    events.push(GameEvent::new(kind, state.elapsed_ticks, entity, value));
}
