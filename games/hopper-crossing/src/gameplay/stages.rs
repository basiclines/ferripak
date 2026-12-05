use super::{
    entities::{BOARD_COLUMNS, CELL_Q8, Direction, FIRST_RIVER_ROW, FIRST_ROAD_ROW},
    state::{GameSnapshot, GameState},
};

const ROAD_SPEEDS_MILLI: [u32; 5] = [1_250, 1_550, 1_850, 1_400, 2_100];
const RIVER_SPEEDS_MILLI: [u32; 5] = [550, 720, 880, 620, 960];
const Q16_ONE: u64 = 65_536;
const TICKS_PER_SECOND: u64 = super::state::TICKS_PER_SECOND as u64;
const BOARD_WIDTH_Q8: i64 = BOARD_COLUMNS as i64 * CELL_Q8 as i64;
pub const TIDE_CYCLE_TICKS: u32 = 240;
pub const TIDE_TELEGRAPH_TICKS: u32 = 30;
pub const TIDE_SUBMERGED_TICKS: u32 = 90;
pub const SURGE_DURATION_TICKS: u16 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneKind {
    Road,
    River,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneProfile {
    pub kind: LaneKind,
    pub lane: u8,
    pub base_speed_milli: u32,
    pub direction: i8,
}

#[derive(Clone, Copy)]
pub struct StageView<'a> {
    stage: u8,
    wave: u8,
    timer_ticks: u16,
    stage_seed: u32,
    lane_phases: &'a [u16; 10],
}

impl<'a> From<&'a GameState> for StageView<'a> {
    fn from(state: &'a GameState) -> Self {
        Self {
            stage: state.run.stage,
            wave: state.run.wave,
            timer_ticks: state.run.timer_ticks,
            stage_seed: state.run.stage_seed,
            lane_phases: &state.world.lane_phases,
        }
    }
}

impl<'a> From<&'a GameSnapshot> for StageView<'a> {
    fn from(snapshot: &'a GameSnapshot) -> Self {
        Self {
            stage: snapshot.stage,
            wave: snapshot.wave,
            timer_ticks: snapshot.timer_ticks,
            stage_seed: snapshot.stage_seed,
            lane_phases: &snapshot.lane_phases,
        }
    }
}

impl StageView<'_> {
    pub fn traffic_count(self, lane: u8) -> u8 {
        3 + (mix(self.stage_seed ^ u32::from(lane) * 0x27d4_eb2d) % 3) as u8
    }

    pub fn carrier_count(self, lane: u8) -> u8 {
        2 + (mix(self.stage_seed.rotate_left(7) ^ u32::from(lane) * 0x1656_67b1) % 3) as u8
    }

    pub fn traffic_x_q8(self, lane: u8, slot: u8, tick: u32) -> i32 {
        let profile = LaneProfile::new(LaneKind::Road, lane);
        moving_x_q8(
            self.lane_phases,
            lane,
            slot,
            tick,
            self.traffic_count(lane),
            profile.speed_q16(self.wave),
            profile.direction,
        )
    }

    pub fn carrier_x_q8(self, lane: u8, slot: u8, tick: u32) -> i32 {
        let profile = LaneProfile::new(LaneKind::River, lane);
        moving_x_q8(
            self.lane_phases,
            lane + 5,
            slot,
            tick,
            self.carrier_count(lane),
            profile.speed_q16(self.wave),
            profile.direction,
        )
    }

    pub fn submerged_lane(self) -> u8 {
        (mix(self.stage_seed.rotate_left(13)) % 5) as u8
    }

    pub fn lane_is_submerged(self, lane: u8, tick: u32) -> bool {
        let phase = self.tide_phase(lane, tick);
        lane == self.submerged_lane()
            && (TIDE_TELEGRAPH_TICKS..TIDE_TELEGRAPH_TICKS + TIDE_SUBMERGED_TICKS).contains(&phase)
    }

    pub fn lane_is_telegraphing(self, lane: u8, tick: u32) -> bool {
        let phase = self.tide_phase(lane, tick);
        lane == self.submerged_lane() && phase < TIDE_TELEGRAPH_TICKS
    }

    pub fn surge_active(self) -> bool {
        self.stage % 3 == 0 && self.timer_ticks <= SURGE_DURATION_TICKS
    }

    pub fn surge_lane(self) -> u8 {
        (mix(self.stage_seed ^ 0x1ceb_4a7e) % 5) as u8
    }

    pub fn icebreaker_x_q8(self) -> i32 {
        let duration = u32::from(SURGE_DURATION_TICKS);
        let elapsed = duration.saturating_sub(u32::from(self.timer_ticks));
        let progress = elapsed.min(duration) as i64;
        let travel = BOARD_WIDTH_Q8 + 666;
        let offset = travel * progress / i64::from(SURGE_DURATION_TICKS);
        if mix(self.stage_seed) & 1 == 0 {
            (-333 + offset) as i32
        } else {
            (BOARD_WIDTH_Q8 + 333 - offset) as i32
        }
    }

    pub fn carrier_length_q8(self, lane: u8, slot: u8) -> i32 {
        carrier_length_q8_for_seed(self.stage_seed, lane, slot)
    }

    fn tide_phase(self, lane: u8, tick: u32) -> u32 {
        (tick + u32::from(self.lane_phases[usize::from(lane + 5)])) % TIDE_CYCLE_TICKS
    }
}

impl LaneProfile {
    pub const fn new(kind: LaneKind, lane: u8) -> Self {
        let speeds = match kind {
            LaneKind::Road => ROAD_SPEEDS_MILLI,
            LaneKind::River => RIVER_SPEEDS_MILLI,
        };
        Self {
            kind,
            lane,
            base_speed_milli: speeds[lane as usize % 5],
            direction: if lane % 2 == 0 { 1 } else { -1 },
        }
    }

    pub fn speed_q16(self, wave: u8) -> i32 {
        let multiplier = (100 + 12 * u32::from(wave.saturating_sub(1))).min(160);
        let scaled = u64::from(self.base_speed_milli) * u64::from(multiplier) * Q16_ONE;
        ((scaled + 50_000) / 100_000) as i32
    }
}

pub fn initialize(state: &mut GameState) {
    state.run.rng_state = state.run.stage_seed.max(1);
    for index in 0..state.world.lane_phases.len() {
        state.world.lane_phases[index] = random_next(state) as u16;
    }
}

pub fn next_seed(seed: u32, stage: u8) -> u32 {
    mix(seed ^ u32::from(stage).wrapping_mul(0x85eb_ca6b)).max(1)
}

pub const fn dock_x(target: u8) -> i16 {
    match target % 3 {
        0 => 1,
        1 => 5,
        _ => 9,
    }
}

pub fn road_speed_q16(state: &GameState, lane: u8) -> i32 {
    LaneProfile::new(LaneKind::Road, lane).speed_q16(state.run.wave)
}

pub fn river_speed_q16(state: &GameState, lane: u8) -> i32 {
    LaneProfile::new(LaneKind::River, lane).speed_q16(state.run.wave)
}

pub fn traffic_count(state: &GameState, lane: u8) -> u8 {
    StageView::from(state).traffic_count(lane)
}

pub fn carrier_count(state: &GameState, lane: u8) -> u8 {
    StageView::from(state).carrier_count(lane)
}

pub fn traffic_x_q8(state: &GameState, lane: u8, slot: u8, tick: u32) -> i32 {
    StageView::from(state).traffic_x_q8(lane, slot, tick)
}

pub fn carrier_x_q8(state: &GameState, lane: u8, slot: u8, tick: u32) -> i32 {
    StageView::from(state).carrier_x_q8(lane, slot, tick)
}

fn moving_x_q8(
    lane_phases: &[u16; 10],
    phase_index: u8,
    slot: u8,
    tick: u32,
    count: u8,
    speed_q16: i32,
    direction: i8,
) -> i32 {
    let phase = i64::from(lane_phases[usize::from(phase_index)]);
    let phase_x = phase * BOARD_WIDTH_Q8 / 65_536;
    let spacing = BOARD_WIDTH_Q8 / i64::from(count);
    let velocity =
        i64::from(speed_q16) * i64::from(tick) * 256 / (Q16_ONE as i64 * TICKS_PER_SECOND as i64);
    (phase_x + spacing * i64::from(slot) + velocity * i64::from(direction))
        .rem_euclid(BOARD_WIDTH_Q8) as i32
}

pub fn submerged_lane(state: &GameState) -> u8 {
    StageView::from(state).submerged_lane()
}

pub fn lane_is_submerged(state: &GameState, lane: u8, tick: u32) -> bool {
    StageView::from(state).lane_is_submerged(lane, tick)
}

pub fn lane_is_telegraphing(state: &GameState, lane: u8, tick: u32) -> bool {
    StageView::from(state).lane_is_telegraphing(lane, tick)
}

pub fn surge_active(state: &GameState) -> bool {
    StageView::from(state).surge_active()
}

pub fn surge_lane(state: &GameState) -> u8 {
    StageView::from(state).surge_lane()
}

pub fn icebreaker_x_q8(state: &GameState) -> i32 {
    StageView::from(state).icebreaker_x_q8()
}

pub fn direction_for_lane(lane: u8, kind: LaneKind) -> Direction {
    if LaneProfile::new(kind, lane).direction > 0 {
        Direction::East
    } else {
        Direction::West
    }
}

pub fn spark_position(id: u8, seed: u32) -> (i16, i16) {
    let value = mix(seed ^ u32::from(id).wrapping_mul(0x9e37_79b9));
    ((value % 11) as i16, (1 + ((value >> 8) % 11)) as i16)
}

pub fn spark_position_at(id: u8, seed: u32, tick: u32) -> (i16, i16) {
    let (x, y) = spark_position(id, seed);
    let direction = if mix(seed ^ u32::from(id)) & 1 == 0 {
        1
    } else {
        -1
    };
    (
        (x + direction * ((tick / 90) % 11) as i16).rem_euclid(11),
        y,
    )
}

pub fn carrier_length_q8(state: &GameState, lane: u8, slot: u8) -> i32 {
    StageView::from(state).carrier_length_q8(lane, slot)
}

fn carrier_length_q8_for_seed(stage_seed: u32, lane: u8, slot: u8) -> i32 {
    435 + (mix(stage_seed ^ u32::from(lane) * 31 + u32::from(slot) * 131) % 232) as i32
}

pub const fn vehicle_length_q8(lane: u8, slot: u8) -> i32 {
    184 + ((slot + lane) % 4) as i32 * 79
}

pub fn claim_reward(state: &mut GameState, reward_id: u16) -> bool {
    let byte = usize::from(reward_id / 8);
    let bit = reward_id % 8;
    let mask = 1 << bit;
    let was_new = state.rewind.reward_ledger[byte] & mask == 0;
    state.rewind.reward_ledger[byte] |= mask;
    was_new
}

pub fn random_next(state: &mut GameState) -> u32 {
    state.run.rng_state = mix(state.run.rng_state);
    state.run.rng_state
}

fn mix(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

pub const fn lane_row(kind: LaneKind, lane: u8) -> i16 {
    match kind {
        LaneKind::Road => FIRST_ROAD_ROW + lane as i16,
        LaneKind::River => FIRST_RIVER_ROW + lane as i16,
    }
}
