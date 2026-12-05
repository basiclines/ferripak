use super::{
    super::{
        entities::{
            BOARD_COLUMNS, BOARD_ROWS, CELL_Q8, Courier, Direction, FIRST_RIVER_ROW, GridPosition,
            LAST_RIVER_ROW, START_ROW,
        },
        physics, stages,
        state::{ATTRACT_TICKS, GameMode, GameState},
    },
    GameEvent, GameEventKind, InputFrame, LETHAL_GRACE_TICKS, MAX_CHARGE_UNITS,
    history as rules_history, progression as rules_progression,
};

pub(super) fn update_active(
    state: &mut GameState,
    input: InputFrame,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    if pause_if_requested(state, input, attract, events)
        || rewind_if_requested(state, input, attract, events)
    {
        return;
    }

    if attract {
        state.run.stage_clear_ticks = state.run.stage_clear_ticks.saturating_add(1);
    } else {
        rules_history::push_history(state);
    }
    state.tick = state.tick.wrapping_add(1);
    state.world.held_input = u16::from(input.brake);

    if state.courier.lethal_grace > 0 {
        rules_progression::advance_lethal_grace(state, attract, events);
        return;
    }
    if time_expired(state, attract, events) {
        return;
    }
    emit_environment_events(state, attract, events);

    let Some((position, landed)) = advance_motion(state, input, attract, events) else {
        return;
    };
    physics::collect_sparks(state, position, attract, events);
    physics::detect_near_misses(state, position, attract, events);
    resolve_landing(state, landed, attract, events);
    finish_attract(state, attract, events);
}

fn pause_if_requested(
    state: &mut GameState,
    input: InputFrame,
    attract: bool,
    events: &mut Vec<GameEvent>,
) -> bool {
    if !attract && input.pause {
        state.mode = GameMode::Paused;
        events.push(GameEvent::new(GameEventKind::Paused, state.tick));
        return true;
    }
    false
}

fn rewind_if_requested(
    state: &mut GameState,
    input: InputFrame,
    attract: bool,
    events: &mut Vec<GameEvent>,
) -> bool {
    !attract && input.rewind && rules_history::rewind(state, events)
}

fn time_expired(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) -> bool {
    if !attract {
        state.run.timer_ticks = state.run.timer_ticks.saturating_sub(1);
    }
    if !attract && state.run.timer_ticks == 0 {
        state.courier.lethal_grace = LETHAL_GRACE_TICKS;
        events.push(GameEvent::new(GameEventKind::Collision, state.tick));
        return true;
    }
    false
}

fn emit_environment_events(state: &GameState, attract: bool, events: &mut Vec<GameEvent>) {
    if !attract && state.run.stage % 3 == 0 && state.run.timer_ticks == stages::SURGE_DURATION_TICKS
    {
        events.push(GameEvent::new(GameEventKind::SurgeStart, state.tick));
    }
    let lane = stages::submerged_lane(state);
    let phase = state.tick + u32::from(state.world.lane_phases[usize::from(lane + 5)]);
    if !attract && phase % stages::TIDE_CYCLE_TICKS == 0 {
        events.push(GameEvent::new(GameEventKind::SubmergeTelegraph, state.tick));
    }
}

fn advance_motion(
    state: &mut GameState,
    input: InputFrame,
    attract: bool,
    events: &mut Vec<GameEvent>,
) -> Option<((i16, i16), bool)> {
    let landing_protected = state.courier.landing_grace > 0;
    let previous = state.courier.current_q8;
    queue_hop(state, input.hop);
    if state.courier.lethal_grace > 0 {
        return None;
    }
    let landed = update_pose(state);
    let position = state.courier.current_q8;
    if !attract && !landing_protected && physics::road_collision(state, previous, position) {
        collision(state, events);
        return None;
    }
    if !attract && physics::icebreaker_collision(state, position) {
        collision(state, events);
        return None;
    }
    if !update_carrier(state, position, landed, attract, events) {
        return None;
    }
    Some((state.courier.current_q8, landed))
}

fn collision(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.courier.lethal_grace = LETHAL_GRACE_TICKS;
    events.push(GameEvent::new(GameEventKind::Collision, state.tick));
}

fn update_carrier(
    state: &mut GameState,
    position: (i16, i16),
    landed: bool,
    attract: bool,
    events: &mut Vec<GameEvent>,
) -> bool {
    let in_river = (FIRST_RIVER_ROW * CELL_Q8..=LAST_RIVER_ROW * CELL_Q8).contains(&position.1);
    if in_river && (!state.courier.hopping() || landed) {
        if !physics::update_carrier(state, position) && !attract {
            collision(state, events);
            return false;
        }
    } else {
        state.world.carrier_lane = -1;
    }
    true
}

fn resolve_landing(
    state: &mut GameState,
    landed: bool,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    if landed && !attract {
        rules_progression::score_clean_hop(state, events);
        rules_progression::attempt_delivery(state, events);
    } else if landed {
        events.push(GameEvent::new(GameEventKind::Hop, state.tick));
        if state.courier.position.y == super::super::entities::DOCK_ROW {
            events.push(GameEvent::new(GameEventKind::DeliveryAttempt, state.tick));
            state.courier = Courier::new(GridPosition::new(5, START_ROW));
            state.courier.rewind_charges = MAX_CHARGE_UNITS;
        }
    }
}

fn finish_attract(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    if attract && state.run.stage_clear_ticks >= ATTRACT_TICKS {
        state.mode = GameMode::Title;
        state.run.stage_clear_ticks = 0;
        state.run.timer_ticks = 300;
        events.push(GameEvent::new(GameEventKind::AttractFinished, state.tick));
    }
}

fn queue_hop(state: &mut GameState, fresh: Option<Direction>) {
    if let Some(direction) = fresh {
        state.courier.pending = Some(direction);
        state.courier.pending_age = super::INPUT_BUFFER_TICKS;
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
    let elapsed = state.courier.hop_elapsed.min(super::HOP_TICKS);
    let from = state.courier.hop_from_q8;
    let to = state.courier.hop_to_q8;
    state.courier.current_q8 = (
        from.0 + (to.0 - from.0) * i16::from(elapsed) / i16::from(super::HOP_TICKS),
        from.1 + (to.1 - from.1) * i16::from(elapsed) / i16::from(super::HOP_TICKS),
    );
    if elapsed >= super::HOP_TICKS {
        state.courier.position = GridPosition::from_q8(to.0, to.1);
        state.courier.current_q8 = to;
        state.courier.hop_elapsed = 0;
        state.courier.landing_grace = super::LANDING_GRACE_TICKS;
    } else {
        state.courier.hop_elapsed = elapsed + 1;
        state.courier.landing_grace = state.courier.landing_grace.saturating_sub(1);
    }
    !state.courier.hopping()
}
