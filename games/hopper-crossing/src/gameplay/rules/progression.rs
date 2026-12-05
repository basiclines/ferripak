use super::{
    super::{
        entities::{Courier, GridPosition, START_ROW},
        stages,
        state::{GameMode, GameState, TICKS_PER_SECOND},
    },
    GameEvent, GameEventKind, MAX_CHARGE_UNITS,
};

pub(super) fn score_clean_hop(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.courier.position
        != GridPosition::from_q8(state.courier.hop_to_q8.0, state.courier.hop_to_q8.1)
    {
        return;
    }
    state.run.combo = state.run.combo.saturating_add(1);
    if state.mode == GameMode::Playing {
        state.score = state.score.saturating_add(10);
        if state.run.combo == 3 || state.run.combo == 5 {
            state.score = state.score.saturating_add(25);
        }
    }
    events.push(GameEvent::new(GameEventKind::Hop, state.tick));
}

pub(super) fn attempt_delivery(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let position = state.courier.position;
    if position.y != super::super::entities::DOCK_ROW {
        return;
    }
    events.push(GameEvent::new(GameEventKind::DeliveryAttempt, state.tick));
    if position.x != stages::dock_x(state.run.target) {
        return;
    }
    state.run.deliveries = state.run.deliveries.saturating_add(1);
    if state.run.deliveries < 3 {
        state.run.target = next_target(state);
    }
    state.score = state
        .score
        .saturating_add(100 + u32::from(state.run.timer_ticks / TICKS_PER_SECOND) * 2);
    events.push(GameEvent::new(GameEventKind::Delivery, state.tick));
    let lives = state.courier.lives;
    let charges = state.courier.rewind_charges;
    state.courier = Courier::new(GridPosition::new(5, START_ROW));
    state.courier.lives = lives;
    state.courier.rewind_charges = charges;
    if state.run.deliveries >= 3 {
        state.score = state.score.saturating_add(500);
        if lives == 3 {
            state.score = state.score.saturating_add(250);
        }
        state.mode = GameMode::StageClear;
        state.run.stage_clear_ticks = 0;
        state.clear_history();
        events.push(GameEvent::new(GameEventKind::StageClear, state.tick));
    }
}

fn next_target(state: &mut GameState) -> u8 {
    let first_target = (state.run.stage_seed % 3) as u8;
    let mut candidate = (stages::random_next(state) % 3) as u8;
    while candidate == first_target || candidate == state.run.target {
        candidate = (candidate + 1) % 3;
    }
    candidate
}

pub(super) fn update_stage_clear(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.run.stage_clear_ticks = state.run.stage_clear_ticks.saturating_add(1);
    if state.run.stage_clear_ticks < 60 {
        return;
    }
    state.run.stage = state.run.stage.saturating_add(1);
    state.run.wave = state.run.stage;
    state.run.deliveries = 0;
    state.run.stage_seed = stages::next_seed(state.run.stage_seed, state.run.stage);
    state.run.target = (state.run.stage_seed % 3) as u8;
    state.run.timer_ticks = super::super::state::STAGE_TICKS as u16;
    state.world.pickup_mask = 0;
    state.rewind.reward_ledger = [0; 48];
    let lives = state.courier.lives;
    let charges = state.courier.rewind_charges;
    state.courier = Courier::new(GridPosition::new(5, START_ROW));
    state.courier.lives = lives;
    state.courier.rewind_charges = charges;
    state.mode = GameMode::Playing;
    state.run.stage_clear_ticks = 0;
    stages::initialize(state);
    events.push(GameEvent::new(GameEventKind::StageStart, state.tick));
}

pub(super) fn advance_lethal_grace(
    state: &mut GameState,
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    state.courier.lethal_grace = state.courier.lethal_grace.saturating_sub(1);
    if state.courier.lethal_grace != 0 {
        return;
    }
    events.push(GameEvent::new(GameEventKind::LifeLost, state.tick));
    state.run.combo = 0;
    if attract {
        state.courier = Courier::new(GridPosition::new(5, START_ROW));
        state.courier.rewind_charges = MAX_CHARGE_UNITS;
        state.run.timer_ticks = super::super::state::STAGE_TICKS as u16;
        return;
    }
    state.courier.lives = state.courier.lives.saturating_sub(1);
    state.rewind.committed_lives = state.rewind.committed_lives.saturating_add(1);
    state.clear_history();
    if state.courier.lives == 0 {
        state.mode = GameMode::GameOver;
        events.push(GameEvent::new(GameEventKind::GameOver, state.tick));
    } else {
        let charges = state.courier.rewind_charges;
        state.courier = Courier::new(GridPosition::new(5, START_ROW));
        state.courier.rewind_charges = charges;
        state.run.timer_ticks = super::super::state::STAGE_TICKS as u16;
        events.push(GameEvent::new(GameEventKind::Respawn, state.tick));
    }
}
