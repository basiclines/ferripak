use super::{
    entities::{BOARD_COLUMNS, CELL_Q8, FIRST_RIVER_ROW, FIRST_ROAD_ROW, LAST_RIVER_ROW},
    rules::{GameEvent, GameEventKind, MAX_CHARGE_UNITS, NEAR_MISS_Q8, PLAYER_RADIUS_Q8},
    stages,
    state::{GameSnapshot, GameState},
};

const SPARK_COUNT: u8 = 32;

pub(crate) fn road_collision(
    state: &GameState,
    previous_position: (i16, i16),
    position: (i16, i16),
) -> bool {
    let board_width = i32::from(BOARD_COLUMNS) * 256;
    for lane in 0..5 {
        let row_q8 = (FIRST_ROAD_ROW + i16::from(lane)) * CELL_Q8;
        for slot in 0..stages::traffic_count(state, lane) {
            let width = stages::vehicle_length_q8(lane, slot);
            let old_hazard = stages::traffic_x_q8(state, lane, slot, state.tick.saturating_sub(1));
            let new_hazard = stages::traffic_x_q8(state, lane, slot, state.tick);
            let hazard_delta = wrapped_delta(old_hazard, new_hazard, board_width);
            for sample in 0..=2 {
                let player_x = interpolate(previous_position.0, position.0, sample);
                let player_y = interpolate(previous_position.1, position.1, sample);
                if (i32::from(player_y) - i32::from(row_q8)).abs() > PLAYER_RADIUS_Q8 + 30 {
                    continue;
                }
                let hazard_x = (old_hazard + hazard_delta * sample / 2).rem_euclid(board_width);
                if circular_distance(i32::from(player_x), hazard_x, board_width)
                    <= PLAYER_RADIUS_Q8 + width / 2
                {
                    return true;
                }
            }
        }
    }

    false
}

pub(crate) fn icebreaker_collision(state: &GameState, position: (i16, i16)) -> bool {
    if !stages::surge_active(state) {
        return false;
    }
    let lane = stages::surge_lane(state);
    let row = (FIRST_RIVER_ROW + i16::from(lane)) * CELL_Q8;
    if (i32::from(position.1) - i32::from(row)).abs() > PLAYER_RADIUS_Q8 + 30 {
        return false;
    }
    let center = stages::icebreaker_x_q8(state);
    (i32::from(position.0) - center).abs() <= 333 + PLAYER_RADIUS_Q8
}

fn wrapped_delta(previous: i32, current: i32, width: i32) -> i32 {
    let delta = current - previous;
    if delta > width / 2 {
        delta - width
    } else if delta < -width / 2 {
        delta + width
    } else {
        delta
    }
}

fn interpolate(from: i16, to: i16, sample: i32) -> i16 {
    from + ((i32::from(to) - i32::from(from)) * sample / 2) as i16
}

pub(crate) fn update_carrier(state: &mut GameState, position: (i16, i16)) -> bool {
    let row = i32::from(position.1).div_euclid(i32::from(CELL_Q8));
    if !(i32::from(FIRST_RIVER_ROW)..=i32::from(LAST_RIVER_ROW)).contains(&row) {
        state.world.carrier_lane = -1;
        return true;
    }
    let lane = (row - i32::from(FIRST_RIVER_ROW)) as u8;
    if stages::lane_is_submerged(state, lane, state.tick) {
        state.world.carrier_lane = -1;
        return false;
    }
    for slot in 0..stages::carrier_count(state, lane) {
        let carrier_x = stages::carrier_x_q8(state, lane, slot, state.tick);
        if circular_distance(
            i32::from(position.0),
            carrier_x,
            i32::from(BOARD_COLUMNS) * 256,
        ) > stages::carrier_length_q8(state, lane, slot) / 2 - PLAYER_RADIUS_Q8
        {
            continue;
        }
        if !carry_with_carrier(state, lane, slot, carrier_x, position) {
            return false;
        }
        state.world.carrier_lane = lane as i8;
        state.world.carrier_slot = slot;
        state.world.carrier_offset = (i32::from(state.courier.current_q8.0) - carrier_x)
            .rem_euclid(BOARD_COLUMNS as i32 * 256) as u16;
        return true;
    }
    state.world.carrier_lane = -1;
    false
}

fn carry_with_carrier(
    state: &mut GameState,
    lane: u8,
    slot: u8,
    carrier_x: i32,
    position: (i16, i16),
) -> bool {
    if state.courier.hopping()
        || state.world.carrier_lane != lane as i8
        || state.world.carrier_slot != slot
    {
        return true;
    }
    let previous = stages::carrier_x_q8(state, lane, slot, state.tick.saturating_sub(1));
    let mut delta = carrier_x - previous;
    let board_width = i32::from(BOARD_COLUMNS) * 256;
    if delta > board_width / 2 {
        delta -= board_width;
    } else if delta < -board_width / 2 {
        delta += board_width;
    }
    if state.world.held_input & 1 != 0 {
        delta = delta * 35 / 100;
    }
    let carried_x = i32::from(position.0) + delta;
    if !(0..board_width).contains(&carried_x) {
        state.world.carrier_lane = -1;
        return false;
    }
    state.courier.current_q8.0 = carried_x as i16;
    state.courier.position.x = carried_x as i16 / CELL_Q8;
    true
}

pub(crate) fn collect_sparks(
    state: &mut GameState,
    position: (i16, i16),
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    for id in 0..SPARK_COUNT {
        let mask = 1_u32 << id;
        if state.world.pickup_mask & mask != 0 {
            continue;
        }
        let (x, y) = stages::spark_position_at(id, state.run.stage_seed, state.tick);
        if (i32::from(position.0) - i32::from(x * CELL_Q8)).abs() > PLAYER_RADIUS_Q8
            || (i32::from(position.1) - i32::from(y * CELL_Q8)).abs() > PLAYER_RADIUS_Q8
        {
            continue;
        }
        state.world.pickup_mask |= mask;
        if stages::claim_reward(state, u16::from(id)) {
            if !attract {
                state.score = state.score.saturating_add(50);
                state.courier.rewind_charges = state
                    .courier
                    .rewind_charges
                    .saturating_add(1)
                    .min(MAX_CHARGE_UNITS);
            }
            events.push(GameEvent::new(GameEventKind::Spark, state.tick));
        }
    }
}

pub(crate) fn detect_near_misses(
    state: &mut GameState,
    position: (i16, i16),
    attract: bool,
    events: &mut Vec<GameEvent>,
) {
    let y = i32::from(position.1);
    for lane in 0..5 {
        let lane_y = i32::from(FIRST_ROAD_ROW + i16::from(lane)) * 256;
        if (y - lane_y).abs() > NEAR_MISS_Q8 + 120 {
            continue;
        }
        for slot in 0..stages::traffic_count(state, lane) {
            let id = 32 + u16::from(lane) * 5 + u16::from(slot);
            if reward_claimed(state, id) {
                continue;
            }
            let x = stages::traffic_x_q8(state, lane, slot, state.tick);
            let distance =
                circular_distance(i32::from(position.0), x, i32::from(BOARD_COLUMNS) * 256);
            let width = stages::vehicle_length_q8(lane, slot);
            let threshold = PLAYER_RADIUS_Q8 + width / 2;
            if distance <= threshold || distance > threshold + NEAR_MISS_Q8 {
                continue;
            }
            stages::claim_reward(state, id);
            if !attract {
                state.courier.rewind_charges = state
                    .courier
                    .rewind_charges
                    .saturating_add(1)
                    .min(MAX_CHARGE_UNITS);
            }
            events.push(GameEvent::new(GameEventKind::NearMiss, state.tick));
        }
    }
}

fn reward_claimed(state: &GameState, reward_id: u16) -> bool {
    let byte = usize::from(reward_id / 8);
    let bit = reward_id % 8;
    state.rewind.reward_ledger[byte] & (1 << bit) != 0
}

pub fn path_is_safe(snapshot: &GameSnapshot, direction: super::entities::Direction) -> bool {
    let start = snapshot.courier.position;
    let end = start.translated(direction);
    if end.x < 0 || end.x >= BOARD_COLUMNS || end.y < 0 || end.y >= super::entities::BOARD_ROWS {
        return false;
    }
    let state = snapshot_state(snapshot);
    for step in 1..=super::rules::HOP_TICKS {
        let x = start.x_q8() + (end.x_q8() - start.x_q8()) * i16::from(step) / 10;
        let y = start.y_q8() + (end.y_q8() - start.y_q8()) * i16::from(step) / 10;
        let tick = snapshot.tick + u32::from(step);
        if position_hits_road(&state, (x, y), tick) {
            return false;
        }
        if y >= FIRST_RIVER_ROW * CELL_Q8 && y <= LAST_RIVER_ROW * CELL_Q8 {
            let lane = (y / CELL_Q8 - FIRST_RIVER_ROW) as u8;
            if stages::lane_is_submerged(&state, lane, tick) {
                return false;
            }
        }
    }
    if (FIRST_RIVER_ROW..=LAST_RIVER_ROW).contains(&end.y) {
        let lane = (end.y - FIRST_RIVER_ROW) as u8;
        if !has_carrier(&state, lane, end.x_q8(), snapshot.tick + 10) {
            return false;
        }
    }
    true
}

fn has_carrier(state: &GameState, lane: u8, x: i16, tick: u32) -> bool {
    if stages::lane_is_submerged(state, lane, tick) {
        return false;
    }
    for slot in 0..stages::carrier_count(state, lane) {
        let carrier_x = stages::carrier_x_q8(state, lane, slot, tick);
        if circular_distance(i32::from(x), carrier_x, i32::from(BOARD_COLUMNS) * 256)
            <= stages::carrier_length_q8(state, lane, slot) / 2 - PLAYER_RADIUS_Q8
        {
            return true;
        }
    }
    false
}

fn position_hits_road(state: &GameState, position: (i16, i16), tick: u32) -> bool {
    for lane in 0..5 {
        let lane_y = (FIRST_ROAD_ROW + i16::from(lane)) * CELL_Q8;
        if (i32::from(position.1) - i32::from(lane_y)).abs() > PLAYER_RADIUS_Q8 + 30 {
            continue;
        }
        for slot in 0..stages::traffic_count(state, lane) {
            let x = stages::traffic_x_q8(state, lane, slot, tick);
            let width = stages::vehicle_length_q8(lane, slot);
            if circular_distance(i32::from(position.0), x, BOARD_COLUMNS as i32 * 256)
                <= PLAYER_RADIUS_Q8 + width / 2
            {
                return true;
            }
        }
    }
    false
}

fn snapshot_state(snapshot: &GameSnapshot) -> GameState {
    let mut state = GameState::with_seed(snapshot.stage_seed, snapshot.session.mode);
    state.tick = snapshot.tick;
    state.run.stage = snapshot.stage;
    state.run.wave = snapshot.wave;
    state.run.target = snapshot.target;
    state.run.deliveries = snapshot.deliveries;
    state.run.timer_ticks = snapshot.timer_ticks;
    state.world.lane_phases = snapshot.lane_phases;
    state.world.pickup_mask = snapshot.pickup_mask;
    state.courier = snapshot.courier;
    state
}

fn circular_distance(a: i32, b: i32, width: i32) -> i32 {
    let distance = (a - b).rem_euclid(width);
    distance.min(width - distance)
}
