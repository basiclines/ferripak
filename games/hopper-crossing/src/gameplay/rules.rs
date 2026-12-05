pub use super::physics::path_is_safe;
use super::{
    entities::{
        BOARD_COLUMNS, BOARD_ROWS, CELL_Q8, Courier, Direction, FIRST_RIVER_ROW, GridPosition,
        LAST_RIVER_ROW, START_ROW,
    },
    physics, stages,
    state::{ATTRACT_TICKS, GameMode, GameState, HISTORY_TICKS, HistoryRecord},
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
    let mut events = Vec::new();
    match state.mode {
        GameMode::Title => update_title(state, input, &mut events),
        GameMode::Attract => update_active(state, input, true, &mut events),
        GameMode::Playing => update_active(state, input, false, &mut events),
        GameMode::Paused => {
            if input.pause || input.start {
                state.mode = GameMode::Playing;
                events.push(GameEvent::new(GameEventKind::Resumed, state.tick));
            }
        }
        GameMode::StageClear => update_stage_clear(state, &mut events),
        GameMode::GameOver => {
            if input.start {
                let best = state.best_score.max(state.score);
                *state = GameState::new_title();
                state.best_score = best;
            }
        }
    }
    events
}

fn update_title(state: &mut GameState, input: InputFrame, events: &mut Vec<GameEvent>) {
    if input.start {
        let best = state.best_score;
        *state = GameState::new();
        state.best_score = best;
        return;
    }
    state.timer_ticks = state.timer_ticks.saturating_sub(1);
    if state.timer_ticks == 0 {
        state.mode = GameMode::Attract;
        state.stage_seed = super::state::ATTRACT_SEED;
        state.stage_clear_ticks = 0;
        state.timer_ticks = super::state::STAGE_TICKS as u16;
        stages::initialize(state);
        state.courier.rewind_charges = MAX_CHARGE_UNITS;
        events.push(GameEvent::new(GameEventKind::StageStart, state.tick));
    }
}

fn update_active(
    state: &mut GameState,
    input: InputFrame,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    if !attract && input.pause {
        state.mode = GameMode::Paused;
        events.push(GameEvent::new(GameEventKind::Paused, state.tick));
        return;
    }
    if !attract && input.rewind && rewind(state, events) {
        return;
    }

    if !attract {
        push_history(state);
    } else {
        state.stage_clear_ticks = state.stage_clear_ticks.saturating_add(1);
    }

    state.tick = state.tick.wrapping_add(1);
    state.held_input = u16::from(input.brake);
    if state.courier.lethal_grace > 0 {
        advance_lethal_grace(state, attract, events);
        return;
    }

    if !attract {
        state.timer_ticks = state.timer_ticks.saturating_sub(1);
    }
    if !attract && state.timer_ticks == 0 {
        state.courier.lethal_grace = LETHAL_GRACE_TICKS;
        events.push(GameEvent::new(GameEventKind::Collision, state.tick));
        return;
    }
    if !attract && state.stage % 3 == 0 && state.timer_ticks == 600 {
        events.push(GameEvent::new(GameEventKind::SurgeStart, state.tick));
    }
    let submerged_lane = stages::submerged_lane(state);
    if !attract
        && (state.tick + u32::from(state.lane_phases[usize::from(submerged_lane + 5)])) % 240 == 0
    {
        events.push(GameEvent::new(GameEventKind::SubmergeTelegraph, state.tick));
    }

    let landing_protected = state.courier.landing_grace > 0;
    let previous_position = state.courier.current_q8;
    queue_hop(state, input.hop);
    if state.courier.lethal_grace > 0 {
        return;
    }
    let landed = update_pose(state);
    let mut position = state.courier.current_q8;
    let y = position.1;

    if !attract && !landing_protected && physics::road_collision(state, previous_position, position)
    {
        state.courier.lethal_grace = LETHAL_GRACE_TICKS;
        events.push(GameEvent::new(GameEventKind::Collision, state.tick));
        return;
    }
    if !attract && physics::icebreaker_collision(state, position) {
        state.courier.lethal_grace = LETHAL_GRACE_TICKS;
        events.push(GameEvent::new(GameEventKind::Collision, state.tick));
        return;
    }
    if y >= FIRST_RIVER_ROW * CELL_Q8
        && y <= LAST_RIVER_ROW * CELL_Q8
        && (!state.courier.hopping() || landed)
    {
        if !physics::update_carrier(state, position) && !attract {
            state.courier.lethal_grace = LETHAL_GRACE_TICKS;
            events.push(GameEvent::new(GameEventKind::Collision, state.tick));
            return;
        }
        position = state.courier.current_q8;
    } else {
        state.carrier_lane = -1;
    }

    physics::collect_sparks(state, position, attract, events);
    physics::detect_near_misses(state, position, attract, events);
    if landed && !attract {
        score_clean_hop(state, events);
        attempt_delivery(state, events);
    } else if landed && attract {
        events.push(GameEvent::new(GameEventKind::Hop, state.tick));
        let pos = state.courier.position;
        if pos.y == super::entities::DOCK_ROW {
            events.push(GameEvent::new(GameEventKind::DeliveryAttempt, state.tick));
            state.courier = Courier::new(GridPosition::new(5, START_ROW));
            state.courier.rewind_charges = MAX_CHARGE_UNITS;
        }
    }

    if attract && state.stage_clear_ticks >= ATTRACT_TICKS {
        state.mode = GameMode::Title;
        state.stage_clear_ticks = 0;
        state.timer_ticks = 300;
        events.push(GameEvent::new(GameEventKind::AttractFinished, state.tick));
    }
}

fn queue_hop(state: &mut GameState, fresh: Option<Direction>) {
    if let Some(direction) = fresh {
        state.courier.pending = Some(direction);
        state.courier.pending_age = INPUT_BUFFER_TICKS;
    } else if state.courier.pending.is_some() {
        state.courier.pending_age = state.courier.pending_age.saturating_sub(1);
        if state.courier.pending_age == 0 {
            state.courier.pending = None;
        }
    }
    if state.courier.hopping() || state.courier.lethal_grace > 0 {
        return;
    }
    if let Some(direction) = state.courier.pending.take() {
        let landing = state.courier.position.translated(direction);
        if landing.x < 0 || landing.x >= BOARD_COLUMNS || landing.y < 0 || landing.y >= BOARD_ROWS {
            state.courier.pending = None;
            state.courier.lethal_grace = LETHAL_GRACE_TICKS;
            return;
        }
        state.courier.pending_age = 0;
        state.courier.hop_from_q8 = state.courier.current_q8;
        state.courier.hop_to_q8 = (landing.x_q8(), landing.y_q8());
        state.courier.hop_elapsed = 1;
    }
}

fn update_pose(state: &mut GameState) -> bool {
    if !state.courier.hopping() {
        if state.courier.landing_grace > 0 {
            state.courier.landing_grace -= 1;
        }
        return false;
    }
    let elapsed = state.courier.hop_elapsed.min(HOP_TICKS);
    let from = state.courier.hop_from_q8;
    let to = state.courier.hop_to_q8;
    state.courier.current_q8 = (
        from.0 + (to.0 - from.0) * i16::from(elapsed) / i16::from(HOP_TICKS),
        from.1 + (to.1 - from.1) * i16::from(elapsed) / i16::from(HOP_TICKS),
    );
    if elapsed >= HOP_TICKS {
        state.courier.position = GridPosition::from_q8(to.0, to.1);
        state.courier.current_q8 = to;
        state.courier.hop_elapsed = 0;
        state.courier.landing_grace = LANDING_GRACE_TICKS;
    } else {
        state.courier.hop_elapsed = elapsed + 1;
        state.courier.landing_grace = state.courier.landing_grace.saturating_sub(1);
    }
    !state.courier.hopping()
}

fn score_clean_hop(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.courier.position
        != GridPosition::from_q8(state.courier.hop_to_q8.0, state.courier.hop_to_q8.1)
    {
        return;
    }
    state.combo = state.combo.saturating_add(1);
    if state.mode == GameMode::Playing {
        state.score = state.score.saturating_add(10);
        if state.combo == 3 || state.combo == 5 {
            state.score = state.score.saturating_add(25);
        }
    }
    events.push(GameEvent::new(GameEventKind::Hop, state.tick));
}

fn attempt_delivery(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let position = state.courier.position;
    if position.y != super::entities::DOCK_ROW {
        return;
    }
    events.push(GameEvent::new(GameEventKind::DeliveryAttempt, state.tick));
    if position.x != stages::dock_x(state.target) {
        return;
    }
    state.deliveries = state.deliveries.saturating_add(1);
    state.target = next_target(state);
    state.score = state
        .score
        .saturating_add(100 + u32::from(state.timer_ticks / 60) * 2);
    events.push(GameEvent::new(GameEventKind::Delivery, state.tick));
    let lives = state.courier.lives;
    let charges = state.courier.rewind_charges;
    state.courier = Courier::new(GridPosition::new(5, START_ROW));
    state.courier.lives = lives;
    state.courier.rewind_charges = charges;
    if state.deliveries >= 3 {
        state.score = state.score.saturating_add(500);
        if lives == 3 {
            state.score = state.score.saturating_add(250);
        }
        state.mode = GameMode::StageClear;
        state.stage_clear_ticks = 0;
        state.clear_history();
        events.push(GameEvent::new(GameEventKind::StageClear, state.tick));
    }
}

fn next_target(state: &mut GameState) -> u8 {
    let candidate = (stages::random_next(state) % 3) as u8;
    if candidate == state.target {
        (state.target + 1) % 3
    } else {
        candidate
    }
}

fn update_stage_clear(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.stage_clear_ticks = state.stage_clear_ticks.saturating_add(1);
    if state.stage_clear_ticks < 60 {
        return;
    }
    state.stage = state.stage.saturating_add(1);
    state.wave = state.stage;
    state.deliveries = 0;
    state.stage_seed = stages::next_seed(state.stage_seed, state.stage);
    state.target = (state.stage_seed % 3) as u8;
    state.timer_ticks = super::state::STAGE_TICKS as u16;
    state.pickup_mask = 0;
    state.reward_ledger = [0; 48];
    let lives = state.courier.lives;
    let charges = state.courier.rewind_charges;
    state.courier = Courier::new(GridPosition::new(5, START_ROW));
    state.courier.lives = lives;
    state.courier.rewind_charges = charges;
    state.mode = GameMode::Playing;
    state.stage_clear_ticks = 0;
    stages::initialize(state);
    events.push(GameEvent::new(GameEventKind::StageStart, state.tick));
}

fn advance_lethal_grace(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    state.courier.lethal_grace = state.courier.lethal_grace.saturating_sub(1);
    if state.courier.lethal_grace != 0 {
        return;
    }
    events.push(GameEvent::new(GameEventKind::LifeLost, state.tick));
    state.combo = 0;
    if attract {
        state.courier = Courier::new(GridPosition::new(5, START_ROW));
        state.courier.rewind_charges = MAX_CHARGE_UNITS;
        state.timer_ticks = super::state::STAGE_TICKS as u16;
        return;
    }
    state.courier.lives = state.courier.lives.saturating_sub(1);
    state.committed_lives = state.committed_lives.saturating_add(1);
    state.clear_history();
    if state.courier.lives == 0 {
        state.mode = GameMode::GameOver;
        events.push(GameEvent::new(GameEventKind::GameOver, state.tick));
    } else {
        let charges = state.courier.rewind_charges;
        state.courier = Courier::new(GridPosition::new(5, START_ROW));
        state.courier.rewind_charges = charges;
        state.timer_ticks = super::state::STAGE_TICKS as u16;
        events.push(GameEvent::new(GameEventKind::Respawn, state.tick));
    }
}

fn push_history(state: &mut GameState) {
    let index = usize::from(state.history_head);
    state.history[index] = HistoryRecord {
        tick: state.tick,
        current_q8: state.courier.current_q8,
        hop_from_q8: state.courier.hop_from_q8,
        hop_to_q8: state.courier.hop_to_q8,
        hop_elapsed: state.courier.hop_elapsed,
        player_flags: u8::from(state.courier.hopping())
            | ((state.courier.landing_grace & 0x03) << 1),
        target: state.target,
        deliveries: state.deliveries,
        score: state.score,
        timer_ticks: state.timer_ticks,
        lives: state.courier.lives,
        combo: state.combo,
        lane_phases: state.lane_phases,
        pickup_mask: state.pickup_mask,
        carrier_lane: state.carrier_lane,
        carrier_slot: state.carrier_slot,
        carrier_offset: state.carrier_offset,
        rng_state: state.rng_state,
        held_input: state.held_input,
    };
    state.history_head = ((index + 1) % HISTORY_TICKS) as u16;
    state.history_count = (usize::from(state.history_count) + 1).min(HISTORY_TICKS) as u16;
}

fn rewind(state: &mut GameState, events: &mut Vec<GameEvent>) -> bool {
    if state.courier.rewind_charges < 3 || usize::from(state.history_count) < HISTORY_TICKS {
        return false;
    }
    let record = state.history[usize::from(state.history_head)];
    let remaining_fuel = state.courier.rewind_charges - 3;
    let lives = state.courier.lives;
    let committed_lives = state.committed_lives;
    let reward_ledger = state.reward_ledger;
    state.tick = record.tick;
    state.courier.current_q8 = record.current_q8;
    state.courier.hop_from_q8 = record.hop_from_q8;
    state.courier.hop_to_q8 = record.hop_to_q8;
    state.courier.position = GridPosition::from_q8(record.current_q8.0, record.current_q8.1);
    state.courier.hop_elapsed = record.hop_elapsed;
    state.courier.landing_grace = (record.player_flags >> 1) & 0x03;
    state.courier.lethal_grace = 0;
    state.courier.pending = None;
    state.courier.pending_age = 0;
    state.courier.lives = lives;
    state.courier.rewind_charges = remaining_fuel;
    state.target = record.target;
    state.deliveries = record.deliveries;
    state.score = record.score;
    state.timer_ticks = record.timer_ticks;
    state.combo = record.combo;
    state.lane_phases = record.lane_phases;
    state.pickup_mask = record.pickup_mask;
    state.carrier_lane = record.carrier_lane;
    state.carrier_slot = record.carrier_slot;
    state.carrier_offset = record.carrier_offset;
    state.rng_state = record.rng_state;
    state.held_input = record.held_input;
    state.committed_lives = committed_lives;
    state.reward_ledger = reward_ledger;
    state.mode = GameMode::Playing;
    state.clear_history();
    events.push(GameEvent::new(GameEventKind::Rewind, state.tick));
    true
}
