use super::{
    super::{
        entities::GridPosition,
        state::{GameState, HISTORY_TICKS, HistoryRecord},
    },
    GameEvent, GameEventKind,
};

pub(super) fn push_history(state: &mut GameState) {
    let index = usize::from(state.rewind.history_head);
    state.rewind.history[index] = HistoryRecord {
        tick: state.tick,
        current_q8: state.courier.current_q8,
        hop_from_q8: state.courier.hop_from_q8,
        hop_to_q8: state.courier.hop_to_q8,
        hop_elapsed: state.courier.hop_elapsed,
        player_flags: u8::from(state.courier.hopping())
            | ((state.courier.landing_grace & 0x03) << 1),
        target: state.run.target,
        deliveries: state.run.deliveries,
        score: state.score,
        timer_ticks: state.run.timer_ticks,
        lives: state.courier.lives,
        combo: state.run.combo,
        lane_phases: state.world.lane_phases,
        pickup_mask: state.world.pickup_mask,
        carrier_lane: state.world.carrier_lane,
        carrier_slot: state.world.carrier_slot,
        carrier_offset: state.world.carrier_offset,
        rng_state: state.run.rng_state,
        held_input: state.world.held_input,
    };
    state.rewind.history_head = ((index + 1) % HISTORY_TICKS) as u16;
    state.rewind.history_count =
        (usize::from(state.rewind.history_count) + 1).min(HISTORY_TICKS) as u16;
}

pub(super) fn rewind(state: &mut GameState, events: &mut Vec<GameEvent>) -> bool {
    if state.courier.rewind_charges < 3 || usize::from(state.rewind.history_count) < HISTORY_TICKS {
        return false;
    }
    let record = state.rewind.history[usize::from(state.rewind.history_head)];
    let remaining_fuel = state.courier.rewind_charges - 3;
    let lives = state.courier.lives;
    let committed_lives = state.rewind.committed_lives;
    let reward_ledger = state.rewind.reward_ledger;
    restore_timeline(state, record, lives, remaining_fuel);
    state.rewind.committed_lives = committed_lives;
    state.rewind.reward_ledger = reward_ledger;
    state.mode = super::super::state::GameMode::Playing;
    state.clear_history();
    events.push(GameEvent::new(GameEventKind::Rewind, state.tick));
    true
}

fn restore_timeline(state: &mut GameState, record: HistoryRecord, lives: u8, remaining_fuel: u8) {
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
    state.run.target = record.target;
    state.run.deliveries = record.deliveries;
    state.score = record.score;
    state.run.timer_ticks = record.timer_ticks;
    state.run.combo = record.combo;
    state.world.lane_phases = record.lane_phases;
    state.world.pickup_mask = record.pickup_mask;
    state.world.carrier_lane = record.carrier_lane;
    state.world.carrier_slot = record.carrier_slot;
    state.world.carrier_offset = record.carrier_offset;
    state.run.rng_state = record.rng_state;
    state.world.held_input = record.held_input;
}
