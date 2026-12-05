use crate::gameplay::{
    GameSnapshot,
    entities::{BOARD_ROWS, DOCK_ROW, FIRST_RIVER_ROW, FIRST_ROAD_ROW},
    stages::{LaneKind as StageLaneKind, LaneProfile, StageView},
};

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
    let stage = StageView::from(snapshot);
    std::array::from_fn(|row| lane_frame(snapshot, stage, row as i16))
}

pub(super) fn moving_objects(snapshot: &GameSnapshot) -> Vec<MovingObject> {
    let stage = StageView::from(snapshot);
    let mut objects = Vec::with_capacity(46);
    for lane in 0..5_u8 {
        add_lane_objects(snapshot, stage, lane, false, &mut objects);
        add_lane_objects(snapshot, stage, lane, true, &mut objects);
    }
    if stage.surge_active() {
        objects.push(icebreaker(stage));
    }
    objects
}

fn lane_frame(snapshot: &GameSnapshot, stage: StageView<'_>, row: i16) -> LaneFrame {
    let (kind, phase_index, lane, direction) = match row {
        0 => (LaneKind::Apron, None, 0, 0),
        FIRST_ROAD_ROW..=5 => {
            let lane = (row - FIRST_ROAD_ROW) as u8;
            (
                LaneKind::Road,
                Some(lane),
                lane,
                LaneProfile::new(StageLaneKind::Road, lane).direction,
            )
        }
        6 => (LaneKind::Median, None, 0, 0),
        FIRST_RIVER_ROW..=11 => {
            let lane = (row - FIRST_RIVER_ROW) as u8;
            (
                LaneKind::River,
                Some(lane + 5),
                lane,
                LaneProfile::new(StageLaneKind::River, lane).direction,
            )
        }
        DOCK_ROW => (LaneKind::Destination, None, 0, 0),
        _ => (LaneKind::Apron, None, 0, 0),
    };
    let phase = phase_index.map_or(0, |index| snapshot.lane_phases[index as usize]);
    LaneFrame {
        row,
        kind,
        direction,
        submerged: kind == LaneKind::River && stage.lane_is_submerged(lane, snapshot.tick),
        warning: kind == LaneKind::River && stage.lane_is_telegraphing(lane, snapshot.tick),
        phase,
    }
}

fn add_lane_objects(
    snapshot: &GameSnapshot,
    stage: StageView<'_>,
    lane: u8,
    river: bool,
    out: &mut Vec<MovingObject>,
) {
    let count = if river {
        stage.carrier_count(lane)
    } else {
        stage.traffic_count(lane)
    };
    let row = if river {
        FIRST_RIVER_ROW + i16::from(lane)
    } else {
        FIRST_ROAD_ROW + i16::from(lane)
    };
    let submerged = river && stage.lane_is_submerged(lane, snapshot.tick);
    let emissive = river && stage.lane_is_telegraphing(lane, snapshot.tick);
    for slot in 0..count {
        let x_q8 = if river {
            stage.carrier_x_q8(lane, slot, snapshot.tick)
        } else {
            stage.traffic_x_q8(lane, slot, snapshot.tick)
        };
        let width = if river {
            stage.carrier_length_q8(lane, slot) as f32 / 256.0
        } else {
            crate::gameplay::stages::vehicle_length_q8(lane, slot) as f32 / 256.0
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
            emissive,
        });
    }
}

fn icebreaker(stage: StageView<'_>) -> MovingObject {
    let x_q8 = stage.icebreaker_x_q8();
    let lane = stage.surge_lane();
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
