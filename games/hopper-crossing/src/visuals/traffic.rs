use crate::gameplay::{
    GameSnapshot,
    entities::{BOARD_COLUMNS, BOARD_ROWS, CELL_Q8, DOCK_ROW, FIRST_RIVER_ROW, FIRST_ROAD_ROW},
};

const ROAD_SPEEDS_MILLI: [u32; 5] = [1_250, 1_550, 1_850, 1_400, 2_100];
const RIVER_SPEEDS_MILLI: [u32; 5] = [550, 720, 880, 620, 960];
const Q16_ONE: i64 = 65_536;
const TICKS_PER_SECOND: i64 = 60;
const BOARD_WIDTH_Q8: i64 = BOARD_COLUMNS as i64 * CELL_Q8 as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneKind {
    Apron,
    Road,
    Median,
    River,
    Destination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneFrame {
    pub row: i16,
    pub kind: LaneKind,
    pub direction: i8,
    pub submerged: bool,
    pub warning: bool,
    pub phase: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovingMesh {
    Hauler,
    ServiceDrone,
    MaintenanceSkiff,
    IceRaft,
    Icebreaker,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovingObject {
    pub kind: MovingMesh,
    pub lane: u8,
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub submerged: bool,
    pub emissive: bool,
}

pub(super) fn lanes(snapshot: &GameSnapshot) -> [LaneFrame; BOARD_ROWS as usize] {
    std::array::from_fn(|row| lane_frame(snapshot, row as i16))
}

pub(super) fn moving_objects(snapshot: &GameSnapshot) -> Vec<MovingObject> {
    let mut objects = Vec::with_capacity(46);
    for lane in 0..5_u8 {
        add_lane_objects(snapshot, lane, false, &mut objects);
        add_lane_objects(snapshot, lane, true, &mut objects);
    }
    if snapshot.stage % 3 == 0 && snapshot.timer_ticks <= 600 {
        objects.push(icebreaker(snapshot));
    }
    objects
}

fn lane_frame(snapshot: &GameSnapshot, row: i16) -> LaneFrame {
    let (kind, phase_index, lane, direction) = match row {
        0 => (LaneKind::Apron, None, 0, 0),
        FIRST_ROAD_ROW..=5 => {
            let lane = (row - FIRST_ROAD_ROW) as u8;
            (LaneKind::Road, Some(lane), lane, lane_direction(lane))
        }
        6 => (LaneKind::Median, None, 0, 0),
        FIRST_RIVER_ROW..=11 => {
            let lane = (row - FIRST_RIVER_ROW) as u8;
            (LaneKind::River, Some(lane + 5), lane, lane_direction(lane))
        }
        DOCK_ROW => (LaneKind::Destination, None, 0, 0),
        _ => (LaneKind::Apron, None, 0, 0),
    };
    let phase = phase_index.map_or(0, |index| snapshot.lane_phases[index as usize]);
    let tide = (snapshot.tick + u32::from(phase)) % 240;
    let selected_tide_lane = (mix(snapshot.stage_seed.rotate_left(13)) % 5) as u8;
    let is_selected_river = kind == LaneKind::River && lane == selected_tide_lane;
    LaneFrame {
        row,
        kind,
        direction,
        submerged: is_selected_river && (30..120).contains(&tide),
        warning: is_selected_river && tide < 30,
        phase,
    }
}

fn add_lane_objects(snapshot: &GameSnapshot, lane: u8, river: bool, out: &mut Vec<MovingObject>) {
    let phase_index = lane + if river { 5 } else { 0 };
    let count = if river {
        2 + (mix(snapshot.stage_seed.rotate_left(7) ^ u32::from(lane) * 0x1656_67b1) % 3) as u8
    } else {
        3 + (mix(snapshot.stage_seed ^ u32::from(lane) * 0x27d4_eb2d) % 3) as u8
    };
    let speeds = if river {
        RIVER_SPEEDS_MILLI
    } else {
        ROAD_SPEEDS_MILLI
    };
    let multiplier = (100 + 12 * u32::from(snapshot.wave.saturating_sub(1))).min(160);
    let speed_q16 =
        (u64::from(speeds[usize::from(lane)]) * u64::from(multiplier) * 65_536 + 50_000) / 100_000;
    let phase = i64::from(snapshot.lane_phases[usize::from(phase_index)]);
    let phase_x = phase * BOARD_WIDTH_Q8 / 65_536;
    let spacing = BOARD_WIDTH_Q8 / i64::from(count);
    let direction = if lane % 2 == 0 { 1_i64 } else { -1_i64 };
    let velocity = speed_q16 as i64 * i64::from(snapshot.tick) * 256 / (Q16_ONE * TICKS_PER_SECOND);
    let row = if river {
        FIRST_RIVER_ROW + i16::from(lane)
    } else {
        FIRST_ROAD_ROW + i16::from(lane)
    };
    let tide_lane = (mix(snapshot.stage_seed.rotate_left(13)) % 5) as u8;
    let tide = (snapshot.tick + u32::from(snapshot.lane_phases[usize::from(lane + 5)])) % 240;
    let submerged = river && lane == tide_lane && (30..120).contains(&tide);
    for slot in 0..count {
        let x_q8 =
            (phase_x + spacing * i64::from(slot) + velocity * direction).rem_euclid(BOARD_WIDTH_Q8);
        let width = if river {
            let seed = snapshot.stage_seed ^ u32::from(lane) * 31 ^ u32::from(slot) * 131;
            (435 + (mix(seed) % 232) as i32) as f32 / 256.0
        } else {
            (184 + u32::from((slot + lane) % 4) * 79) as f32 / 256.0
        };
        out.push(MovingObject {
            kind: if river {
                if slot % 2 == 0 {
                    MovingMesh::MaintenanceSkiff
                } else {
                    MovingMesh::IceRaft
                }
            } else if slot % 3 == 0 {
                MovingMesh::ServiceDrone
            } else {
                MovingMesh::Hauler
            },
            lane: row as u8,
            x: x_q8 as f32 / 256.0,
            z: f32::from(row),
            width,
            submerged,
            emissive: river && lane == tide_lane && tide < 30,
        });
    }
}

fn icebreaker(snapshot: &GameSnapshot) -> MovingObject {
    let elapsed = 600_u32.saturating_sub(u32::from(snapshot.timer_ticks));
    let travel = BOARD_WIDTH_Q8 + 666;
    let offset = travel * i64::from(elapsed.min(600)) / 600;
    let x_q8 = if mix(snapshot.stage_seed) & 1 == 0 {
        -333 + offset
    } else {
        BOARD_WIDTH_Q8 + 333 - offset
    };
    let lane = (mix(snapshot.stage_seed ^ 0x1ceb_4a7e) % 5) as u8;
    MovingObject {
        kind: MovingMesh::Icebreaker,
        lane: (FIRST_RIVER_ROW + i16::from(lane)) as u8,
        x: x_q8 as f32 / 256.0,
        z: (FIRST_RIVER_ROW + i16::from(lane)) as f32,
        width: 3.2,
        submerged: false,
        emissive: true,
    }
}

fn lane_direction(lane: u8) -> i8 {
    if lane % 2 == 0 { 1 } else { -1 }
}

fn mix(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}
