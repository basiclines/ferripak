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
pub(super) const TITLE_ATTRACT_DELAY_TICKS: u16 = 900;
pub const ATTRACT_TICKS: u32 = 1_800;
pub(super) const WARDEN_PHASE_CYCLE_TICKS: u16 = 75;
pub(super) const WARDEN_ATTACK_PHASE_START_TICK: u16 = 30;
pub(super) const NEAR_MISS_COOLDOWN_TICKS: u8 = 90;
pub(super) const NEAR_MISS_SCORE: u32 = 150;
pub(super) const RIBBON_CHARGE_INTERVAL_TICKS: u16 = 30;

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
    let start_edge = pressed(state.input.held_mask, input_mask, START);
    let confirm_edge = pressed(state.input.held_mask, input_mask, CONFIRM);
    let ribbon_edge = pressed(state.input.held_mask, input_mask, RIBBON);
    let long_edge = pressed(state.input.held_mask, input_mask, LONG_RIBBON);
    let short_edge = pressed(state.input.held_mask, input_mask, SHORT_RIBBON);
    let camera_edge = pressed(state.input.held_mask, input_mask, CAMERA);
    let previous_direction = direction_from_mask(state.input.held_mask);
    state.input.held_mask = (input_mask & 0x003f)
        | encode_held_direction(input.direction)
        | (state.input.held_mask & LONG_PATTERN);
    if long_edge {
        state.objectives.ribbon_pattern_long = true;
    } else if short_edge {
        state.objectives.ribbon_pattern_long = false;
    }
    if state.objectives.ribbon_pattern_long {
        state.input.held_mask |= LONG_PATTERN;
    }
    let actions = LiveActions {
        ribbon_edge,
        camera_edge,
        confirm_edge,
        previous_direction,
    };

    match state.run.mode {
        GameMode::Title => {
            let start = start_edge || confirm_edge;
            title_tick(state, start, &mut events);
            if start {
                state.input.held_mask =
                    (input_mask & 0x003f) | encode_held_direction(input.direction);
            }
        }
        GameMode::Attract => {
            if start_edge || (confirm_edge && !objectives::can_open_gate(state)) {
                state.start_run();
                state.input.held_mask =
                    (input_mask & 0x003f) | encode_held_direction(input.direction);
                push(&mut events, GameEventKind::RunStarted, state, 0, 0);
            } else {
                live_tick(state, input, actions, true, &mut events);
            }
        }
        GameMode::Playing => {
            if start_edge {
                state.run.resume_mode = GameMode::Playing;
                state.run.mode = GameMode::Paused;
                push(&mut events, GameEventKind::Paused, state, 0, 0);
            } else {
                live_tick(state, input, actions, false, &mut events);
            }
        }
        GameMode::StageClear => stage_clear_tick(state, start_edge, &mut events),
        GameMode::Paused => {
            if start_edge {
                state.run.mode = state.run.resume_mode;
                push(&mut events, GameEventKind::Resumed, state, 0, 0);
            }
        }
        GameMode::GameOver => {
            if start_edge {
                state.run.mode = GameMode::Title;
                state.timing.mode_timer = 0;
            } else if confirm_edge {
                state.start_run();
                state.input.held_mask = (input_mask & 0x003f)
                    | encode_held_direction(input.direction)
                    | (state.input.held_mask & LONG_PATTERN);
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
        state.timing.mode_timer = state.timing.mode_timer.saturating_add(1);
        if state.timing.mode_timer >= TITLE_ATTRACT_DELAY_TICKS {
            state.run.mode = GameMode::Attract;
            state.timing.elapsed_ticks = 0;
            state.timing.mode_timer = 0;
            state.run.stage = 1;
            state.run.wave = 1;
            state.initialize_wave();
            state.run.mode = GameMode::Attract;
            push(events, GameEventKind::AttractStarted, state, 0, 0);
        }
    }
}

fn stage_clear_tick(state: &mut GameState, start: bool, events: &mut Vec<GameEvent>) {
    if start {
        state.run.resume_mode = GameMode::StageClear;
        state.run.mode = GameMode::Paused;
        push(events, GameEventKind::Paused, state, 0, 0);
        return;
    }
    state.timing.elapsed_ticks = state.timing.elapsed_ticks.saturating_add(1);
    state.timing.mode_timer = state.timing.mode_timer.saturating_sub(1);
    if state.timing.mode_timer == 0 {
        state.run.stage = state.run.stage.saturating_add(1);
        state.run.furthest_stage = state.run.furthest_stage.max(state.run.stage);
        state.run.wave = 1;
        state.initialize_wave();
        state.run.mode = GameMode::Playing;
        push(
            events,
            GameEventKind::StageStarted,
            state,
            0,
            u32::from(state.run.stage),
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
    state.timing.elapsed_ticks = state.timing.elapsed_ticks.saturating_add(1);
    if !attract && actions.camera_edge {
        state.run.camera_mode = match state.run.camera_mode {
            super::state::CameraMode::Overhead => super::state::CameraMode::Chase,
            super::state::CameraMode::Chase => super::state::CameraMode::Overhead,
        };
    }
    if intermission_tick(state, events) {
        return;
    }

    advance_player(state, input, actions, attract, events);
    update_objectives(state, actions, attract, events);
    if state.run.mode == GameMode::StageClear {
        push(events, GameEventKind::TickAdvanced, state, 0, 0);
        return;
    }
    advance_hazards(state, attract, events);
    handle_wave_timeout(state, attract, events);
    loop_attract_run(state, attract, events);
    push(events, GameEventKind::TickAdvanced, state, 0, 0);
}

fn intermission_tick(state: &mut GameState, events: &mut Vec<GameEvent>) -> bool {
    if state.run.mode == GameMode::Attract {
        return false;
    }
    if state.run.mode != GameMode::Playing
        || !state.objectives.gate.open
        || state.timing.mode_timer < INTERMISSION_TIMER_BASE
    {
        return false;
    }
    state.timing.mode_timer -= 1;
    if state.timing.mode_timer == INTERMISSION_TIMER_BASE {
        state.run.wave = state.run.wave.saturating_add(1);
        state.initialize_wave();
        push(
            events,
            GameEventKind::WaveStarted,
            state,
            0,
            u32::from(state.run.wave),
        );
    }
    push(events, GameEventKind::TickAdvanced, state, 0, 0);
    true
}

fn advance_player(
    state: &mut GameState,
    input: InputFrame,
    actions: LiveActions,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    if !attract {
        objectives::update_combo_timer(state);
    }
    if let Some(direction) = input.direction {
        if actions.previous_direction != Some(direction) {
            state.input.buffered_direction = Some(direction);
            state.input.buffer_age = 0;
        } else if state.input.buffered_direction.is_some() {
            age_turn_buffer(state);
        }
    } else if state.input.buffered_direction.is_some() {
        age_turn_buffer(state);
    }

    apply_buffered_turn(state);
    let old_position = state.player.position;
    let speed = PLAYER_STEP + i32::from(state.run.stage.saturating_sub(1).min(10)) * 10;
    state.player.position = physics::move_position(
        &state.world.board,
        state.player.position,
        state.player.heading,
        speed,
    );
    if old_position != state.player.position {
        push(events, GameEventKind::PlayerMoved, state, 0, 0);
    }
}

fn update_objectives(
    state: &mut GameState,
    actions: LiveActions,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    if actions.ribbon_edge {
        objectives::place_ribbon(state, state.objectives.ribbon_pattern_long, events);
    }
    if actions.confirm_edge {
        objectives::open_gate(state, events, attract);
    }
    if state.run.mode == GameMode::Playing || attract {
        objectives::collect_lights(state, attract, events);
    }
}

fn advance_hazards(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    enemies::update_warden(state, events);
    enemies::update_hunters(state, events);
    enemies::check_contacts(state, attract, events);
    enemies::tick_ribbon(state, events);
}

fn handle_wave_timeout(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    if !attract && state.run.mode == GameMode::Playing {
        if state.timing.wave_ticks_remaining > 0 {
            state.timing.wave_ticks_remaining -= 1;
        }
        if state.timing.wave_ticks_remaining == 0 {
            enemies::lose_heart(state, events);
            if state.run.mode == GameMode::Playing {
                state.timing.wave_ticks_remaining = WAVE_TICKS;
            }
        }
    }
}

fn loop_attract_run(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    if attract && state.run.mode == GameMode::Attract && state.timing.elapsed_ticks >= ATTRACT_TICKS
    {
        state.timing.elapsed_ticks = 0;
        state.run.stage = 1;
        state.run.wave = 1;
        state.initialize_wave();
        state.run.mode = GameMode::Attract;
        push(events, GameEventKind::AttractLooped, state, 0, 0);
    }
}

fn age_turn_buffer(state: &mut GameState) {
    state.input.buffer_age = state.input.buffer_age.saturating_add(1);
    if state.input.buffer_age > TURN_BUFFER_TICKS {
        state.input.buffered_direction = None;
        state.input.buffer_age = 0;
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
    let Some(direction) = state.input.buffered_direction else {
        return;
    };
    if direction == state.player.heading {
        state.input.buffered_direction = None;
        state.input.buffer_age = 0;
        return;
    }
    let nearest = stages::nearest_tile(state.player.position);
    if (state.player.position.x - nearest.x).abs() > TURN_SNAP_UNITS
        || (state.player.position.y - nearest.y).abs() > TURN_SNAP_UNITS
        || !physics::can_move(&state.world.board, nearest, direction)
    {
        return;
    }
    state.player.position = nearest;
    state.player.heading = direction;
    state.input.buffered_direction = None;
    state.input.buffer_age = 0;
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
    events.push(GameEvent::new(
        kind,
        state.timing.elapsed_ticks,
        entity,
        value,
    ));
}
