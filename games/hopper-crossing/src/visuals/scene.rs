use crate::gameplay::{
    GameSnapshot,
    entities::{BOARD_ROWS, CELL_Q8, DOCK_ROW},
    rules::HOP_TICKS,
    stages::StageView,
};

use super::{
    QualityTier, environment,
    hud::{self, HudFrame, HudWarning},
    meshes::{self, MeshPlan},
    postfx::{self, EffectCapabilities, EffectPlan},
    traffic,
};

pub use super::environment::{LightingFrame, SceneryKind, SceneryProp, WorldPalette};
pub use super::traffic::{LaneFrame, LaneKind, MovingMesh, MovingObject};

const COURIER_HOP_ARC_HEIGHT: f32 = 0.22;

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraPresentation {
    pub offset: [f32; 2],
    pub bank: f32,
    pub wide: bool,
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
    let palette = environment::palette_for_stage(snapshot.stage);
    let lanes = traffic::lanes(snapshot);
    let objects = traffic::moving_objects(snapshot);
    let warning = warning_for_courier(snapshot, &lanes);
    SceneFrame {
        tick: snapshot.tick,
        tier: effects.active,
        requested_tier: requested,
        hud: hud::build_for(snapshot, effects.active, warning),
        effects,
        meshes: meshes::plan(effects.active),
        palette,
        lighting: environment::lighting_for(snapshot.stage, effects.active),
        scenery: environment::scenery(),
        lanes,
        docks: dock_frames(snapshot),
        courier: courier_pose(snapshot),
        objects,
    }
}
fn courier_pose(snapshot: &GameSnapshot) -> CourierPose {
    let courier = snapshot.courier;
    let progress = (f32::from(courier.hop_elapsed) / f32::from(HOP_TICKS)).clamp(0.0, 1.0);
    let eased = progress * progress * (3.0 - 2.0 * progress);
    let from = courier.hop_from_q8;
    let to = courier.hop_to_q8;
    let x = f32::from(from.0) + f32::from(to.0 - from.0) * eased;
    let z = f32::from(from.1) + f32::from(to.1 - from.1) * eased;
    CourierPose {
        x: x / f32::from(CELL_Q8),
        z: z / f32::from(CELL_Q8),
        lift: if courier.hopping() {
            (progress * std::f32::consts::PI).sin() * COURIER_HOP_ARC_HEIGHT
        } else {
            0.0
        },
        hopping: courier.hopping(),
    }
}

pub fn ultra_camera_offset(courier: CourierPose) -> [f32; 2] {
    [
        ((courier.x - 5.0) * 0.12).clamp(-0.55, 0.55),
        ((courier.z - 6.0) * 0.08).clamp(-0.45, 0.45),
    ]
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
    if StageView::from(snapshot).surge_active() {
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
