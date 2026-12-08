use super::{
    super::{
        entities::GridPosition,
        state::{
            CourierHistory, GameState, HISTORY_TICKS, HistoryRecord, RunHistory, WorldHistory,
        },
    },
    GameEvent, GameEventKind,
};

pub(super) fn push_history(state: &mut GameState) {
    let index = usize::from(state.rewind.history_head);
    state.rewind.history[index] = HistoryRecord {
        tick: state.tick,
        courier: CourierHistory {
            current_q8: state.courier.current_q8,
            hop_from_q8: state.courier.hop_from_q8,
            hop_to_q8: state.courier.hop_to_q8,
            hop_elapsed: state.courier.hop_elapsed,
            player_flags: u8::from(state.courier.hopping())
                | ((state.courier.landing_grace & 0x03) << 1),
            pending: state.courier.pending,
            pending_age: state.courier.pending_age,
            lethal_grace: state.courier.lethal_grace,
            lives: state.courier.lives,
        },
        run: RunHistory {
            target: state.run.target,
            deliveries: state.run.deliveries,
            score: state.score,
            timer_ticks: state.run.timer_ticks,
            combo: state.run.combo,
            rng_state: state.run.rng_state,
        },
        world: WorldHistory {
            lane_phases: state.world.lane_phases,
            pickup_mask: state.world.pickup_mask,
            carrier_lane: state.world.carrier_lane,
            carrier_slot: state.world.carrier_slot,
            carrier_offset: state.world.carrier_offset,
            held_input: state.world.held_input,
        },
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
    state.courier.current_q8 = record.courier.current_q8;
    state.courier.hop_from_q8 = record.courier.hop_from_q8;
    state.courier.hop_to_q8 = record.courier.hop_to_q8;
    state.courier.position =
        GridPosition::from_q8(record.courier.current_q8.0, record.courier.current_q8.1);
    state.courier.hop_elapsed = record.courier.hop_elapsed;
    state.courier.landing_grace = (record.courier.player_flags >> 1) & 0x03;
    state.courier.lethal_grace = record.courier.lethal_grace;
    state.courier.pending = record.courier.pending;
    state.courier.pending_age = record.courier.pending_age;
    state.courier.lives = lives;
    state.courier.rewind_charges = remaining_fuel;
    state.run.target = record.run.target;
    state.run.deliveries = record.run.deliveries;
    state.score = record.run.score;
    state.run.timer_ticks = record.run.timer_ticks;
    state.run.combo = record.run.combo;
    state.world.lane_phases = record.world.lane_phases;
    state.world.pickup_mask = record.world.pickup_mask;
    state.world.carrier_lane = record.world.carrier_lane;
    state.world.carrier_slot = record.world.carrier_slot;
    state.world.carrier_offset = record.world.carrier_offset;
    state.run.rng_state = record.run.rng_state;
    state.world.held_input = record.world.held_input;
}
