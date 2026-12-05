use crate::gameplay::{
    GameSnapshot,
    entities::{BOARD_COLUMNS, BOARD_ROWS, CELL_Q8, DOCK_ROW, FIRST_RIVER_ROW, FIRST_ROAD_ROW},
};

use super::{
    QualityTier,
    hud::{self, HudFrame, HudWarning},
    meshes::{self, MeshPlan},
    postfx::{self, EffectCapabilities, EffectPlan},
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CourierPose {
    pub x: f32,
    pub z: f32,
    pub lift: f32,
    pub hopping: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockFrame {
    pub x: i16,
    pub z: i16,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldPalette {
    pub sky: [u8; 3],
    pub horizon: [u8; 3],
    pub apron: [u8; 3],
    pub road: [u8; 3],
    pub median: [u8; 3],
    pub river: [u8; 3],
    pub bank: [u8; 3],
    pub beacon: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightingFrame {
    pub ambient: f32,
    pub directional: [f32; 3],
    pub key_color: [u8; 3],
    pub rim_color: [u8; 3],
    pub point_lights: u8,
    pub fog_near: f32,
    pub fog_far: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneryProp {
    pub kind: SceneryKind,
    pub x: f32,
    pub z: f32,
    pub height: f32,
    pub emissive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneryKind {
    HorizonSpire,
    FreightArch,
    RiverPylon,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneFrame {
    pub tick: u32,
    pub tier: QualityTier,
    pub requested_tier: QualityTier,
    pub hud: HudFrame,
    pub effects: EffectPlan,
    pub meshes: MeshPlan,
    pub palette: WorldPalette,
    pub lighting: LightingFrame,
    pub scenery: [SceneryProp; 5],
    pub lanes: [LaneFrame; BOARD_ROWS as usize],
    pub docks: [DockFrame; 3],
    pub courier: CourierPose,
    pub objects: Vec<MovingObject>,
}

pub fn build_frame(snapshot: &GameSnapshot, requested: QualityTier) -> SceneFrame {
    build_frame_with_capabilities(snapshot, requested, EffectCapabilities::all_available())
}

pub fn build_frame_with_capabilities(
    snapshot: &GameSnapshot,
    requested: QualityTier,
    capabilities: EffectCapabilities,
) -> SceneFrame {
    let effects = postfx::plan_with_capabilities(requested, capabilities);
    let palette = palette_for_stage(snapshot.stage);
    let lanes = std::array::from_fn(|row| lane_frame(snapshot, row as i16));
    let objects = moving_objects(snapshot);
    let warning = warning_for_courier(snapshot, &lanes);
    SceneFrame {
        tick: snapshot.tick,
        tier: effects.active,
        requested_tier: requested,
        hud: hud::build_for(snapshot, effects.active, warning),
        effects,
        meshes: meshes::plan(effects.active),
        palette,
        lighting: lighting_for(snapshot.stage, effects.active),
        scenery: scenery_for(),
        lanes,
        docks: dock_frames(snapshot),
        courier: courier_pose(snapshot),
        objects,
    }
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

fn moving_objects(snapshot: &GameSnapshot) -> Vec<MovingObject> {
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

fn courier_pose(snapshot: &GameSnapshot) -> CourierPose {
    let courier = snapshot.courier;
    let progress = (f32::from(courier.hop_elapsed) / 10.0).clamp(0.0, 1.0);
    let eased = progress * progress * (3.0 - 2.0 * progress);
    let from = courier.hop_from_q8;
    let to = courier.hop_to_q8;
    let x = f32::from(from.0) + f32::from(to.0 - from.0) * eased;
    let z = f32::from(from.1) + f32::from(to.1 - from.1) * eased;
    CourierPose {
        x: x / f32::from(CELL_Q8),
        z: z / f32::from(CELL_Q8),
        lift: if courier.hopping() {
            (progress * std::f32::consts::PI).sin() * 0.22
        } else {
            0.0
        },
        hopping: courier.hopping(),
    }
}

fn dock_frames(snapshot: &GameSnapshot) -> [DockFrame; 3] {
    [1_i16, 5, 9].map(|x| DockFrame {
        x,
        z: DOCK_ROW,
        active: x == [1, 5, 9][usize::from(snapshot.target % 3)],
    })
}

fn warning_for_courier(
    snapshot: &GameSnapshot,
    lanes: &[LaneFrame; BOARD_ROWS as usize],
) -> HudWarning {
    let row = snapshot
        .courier
        .position
        .y
        .saturating_add(1)
        .clamp(0, DOCK_ROW);
    let next = &lanes[row as usize];
    if snapshot.stage % 3 == 0 && snapshot.timer_ticks <= 600 {
        return HudWarning::Surge;
    }
    if next.kind == LaneKind::River && next.submerged {
        HudWarning::CarrierSubmerged
    } else if next.kind == LaneKind::River && next.warning {
        HudWarning::CarrierSubmerging
    } else {
        HudWarning::None
    }
}

fn scenery_for() -> [SceneryProp; 5] {
    [
        SceneryProp {
            kind: SceneryKind::HorizonSpire,
            x: -3.2,
            z: 17.0,
            height: 7.0,
            emissive: false,
        },
        SceneryProp {
            kind: SceneryKind::HorizonSpire,
            x: 14.2,
            z: 15.5,
            height: 9.0,
            emissive: false,
        },
        SceneryProp {
            kind: SceneryKind::FreightArch,
            x: 5.0,
            z: 13.0,
            height: 2.4,
            emissive: true,
        },
        SceneryProp {
            kind: SceneryKind::RiverPylon,
            x: -0.65,
            z: 9.0,
            height: 1.8,
            emissive: true,
        },
        SceneryProp {
            kind: SceneryKind::RiverPylon,
            x: 11.65,
            z: 10.0,
            height: 1.4,
            emissive: true,
        },
    ]
}

fn palette_for_stage(stage: u8) -> WorldPalette {
    match stage % 4 {
        1 => WorldPalette {
            sky: [8, 18, 31],
            horizon: [19, 53, 73],
            apron: [28, 48, 61],
            road: [36, 44, 52],
            median: [41, 77, 76],
            river: [8, 48, 68],
            bank: [45, 80, 91],
            beacon: [103, 239, 218],
        },
        2 => WorldPalette {
            sky: [17, 15, 35],
            horizon: [62, 35, 83],
            apron: [49, 37, 64],
            road: [47, 42, 59],
            median: [74, 59, 91],
            river: [16, 43, 82],
            bank: [80, 77, 128],
            beacon: [255, 195, 106],
        },
        3 => WorldPalette {
            sky: [29, 15, 24],
            horizon: [101, 43, 53],
            apron: [71, 37, 46],
            road: [56, 38, 42],
            median: [101, 60, 53],
            river: [20, 43, 66],
            bank: [96, 65, 69],
            beacon: [255, 142, 113],
        },
        _ => WorldPalette {
            sky: [8, 24, 34],
            horizon: [19, 70, 87],
            apron: [25, 53, 67],
            road: [32, 48, 57],
            median: [34, 86, 79],
            river: [6, 62, 83],
            bank: [42, 92, 102],
            beacon: [117, 244, 202],
        },
    }
}

fn lighting_for(stage: u8, tier: QualityTier) -> LightingFrame {
    let warm = stage % 3 == 0;
    LightingFrame {
        ambient: match tier {
            QualityTier::Low => 0.36,
            QualityTier::Medium => 0.32,
            QualityTier::High => 0.29,
            QualityTier::Ultra => 0.25,
        },
        directional: [-0.48, 0.82, 0.31],
        key_color: if warm {
            [255, 183, 142]
        } else {
            [170, 226, 255]
        },
        rim_color: if warm {
            [255, 103, 112]
        } else {
            [80, 239, 230]
        },
        point_lights: match tier {
            QualityTier::Low | QualityTier::Medium => 0,
            QualityTier::High | QualityTier::Ultra => 4,
        },
        fog_near: 13.0,
        fog_far: if tier == QualityTier::Ultra {
            27.0
        } else {
            23.0
        },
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
