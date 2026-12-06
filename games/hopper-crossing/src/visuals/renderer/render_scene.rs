use raylib::*;

use crate::gameplay::entities::BOARD_COLUMNS;

use super::{
    color, water::WaterSurface, CameraPresentation, LightingProgram, QualityTier, SceneFrame,
};

const WIDE_CAMERA_HEIGHT_DELTA: f32 = 1.5;
const WIDE_CAMERA_FOV_DELTA: f32 = 2.0;

pub(super) fn camera(tier: QualityTier, presentation: CameraPresentation) -> Camera3D {
    let base_height = if tier == QualityTier::Ultra {
        15.0
    } else {
        13.0
    };
    let base_fovy = if tier == QualityTier::Ultra {
        38.0
    } else {
        42.0
    };
    let offset = presentation.offset;
    let height = base_height
        + if presentation.wide {
            WIDE_CAMERA_HEIGHT_DELTA
        } else {
            0.0
        };
    let fovy = base_fovy
        + if presentation.wide {
            WIDE_CAMERA_FOV_DELTA
        } else {
            0.0
        };
    Camera3D {
        position: vec3(5.0 + offset[0], height, 17.8 + offset[1]),
        target: vec3(5.0 + offset[0], 0.0, 6.0 + offset[1]),
        up: vec3(presentation.bank.sin(), presentation.bank.cos(), 0.0),
        fovy,
        projection: CAMERA_PERSPECTIVE,
    }
}
pub(super) fn draw_world(
    frame: &SceneFrame,
    tier: QualityTier,
    camera: Camera3D,
    program: &LightingProgram,
    water: Option<WaterSurface<'_>>,
    soft_shadow: Option<Shader>,
) {
    ClearBackground(color(frame.palette.sky));
    if program.valid {
        program.set_frame(frame, camera, tier, false);
        BeginShaderMode(program.shader);
    }
    BeginMode3D(camera);
    DrawCube(
        vec3(5.0, -0.5, 6.0),
        13.0,
        0.6,
        15.0,
        color(frame.palette.horizon),
    );
    draw_scenery(frame);
    draw_lanes(frame, tier);
    if let Some(water) = water {
        if program.valid {
            EndShaderMode();
        }
        draw_water(frame, camera, water);
        if program.valid {
            BeginShaderMode(program.shader);
        }
    }
    draw_docks(frame, tier);
    if tier == QualityTier::Ultra {
        if let Some(shader) = soft_shadow {
            if program.valid {
                EndShaderMode();
            }
            super::soft_shadows::draw(frame, shader);
            if program.valid {
                BeginShaderMode(program.shader);
            }
        }
    }
    super::render_objects::draw_objects(frame, tier, program);
    draw_courier(frame, tier);
    draw_sparks(frame, tier);
    EndMode3D();
    if program.valid {
        EndShaderMode();
    }
}

fn draw_scenery(frame: &SceneFrame) {
    for prop in frame.scenery {
        let x = prop.x;
        let z = prop.z;
        match prop.kind {
            super::super::environment::SceneryKind::HorizonSpire => {
                DrawCylinder(
                    vec3(x, prop.height * 0.5, z),
                    0.12,
                    0.72,
                    prop.height,
                    6,
                    color(frame.palette.bank),
                );
            }
            super::super::environment::SceneryKind::FreightArch => {
                DrawCube(
                    vec3(x, prop.height, z),
                    8.0,
                    0.16,
                    0.18,
                    color(frame.palette.beacon),
                );
                DrawCube(
                    vec3(x - 3.9, prop.height * 0.5, z),
                    0.16,
                    prop.height,
                    0.18,
                    color(frame.palette.bank),
                );
                DrawCube(
                    vec3(x + 3.9, prop.height * 0.5, z),
                    0.16,
                    prop.height,
                    0.18,
                    color(frame.palette.bank),
                );
            }
            super::super::environment::SceneryKind::RiverPylon => {
                DrawCylinder(
                    vec3(x, prop.height * 0.5, z),
                    0.28,
                    0.38,
                    prop.height,
                    8,
                    color(frame.palette.bank),
                );
                if prop.emissive {
                    DrawSphere(
                        vec3(x, prop.height + 0.12, z),
                        0.14,
                        color(frame.palette.beacon),
                    );
                }
            }
        }
    }
}

fn draw_lanes(frame: &SceneFrame, tier: QualityTier) {
    for lane in frame.lanes {
        let surface = match lane.kind {
            super::super::traffic::LaneKind::Apron => frame.palette.apron,
            super::super::traffic::LaneKind::Road => frame.palette.road,
            super::super::traffic::LaneKind::Median => frame.palette.median,
            super::super::traffic::LaneKind::River => frame.palette.river,
            super::super::traffic::LaneKind::Destination => frame.palette.apron,
        };
        let river = lane.kind == super::super::traffic::LaneKind::River;
        let surface = if river && tier >= QualityTier::High && lane.submerged {
            [12, 24, 42]
        } else {
            surface
        };
        if !(tier >= QualityTier::High && river && !lane.submerged) {
            DrawCube(
                vec3(5.0, -0.12, f32::from(lane.row)),
                f32::from(BOARD_COLUMNS),
                0.12,
                0.94,
                color(surface),
            );
        }
        if lane.kind == super::super::traffic::LaneKind::Road {
            let marking = color(frame.palette.horizon);
            for x in 1..10 {
                DrawCube(
                    vec3(x as f32, -0.045, f32::from(lane.row)),
                    0.22,
                    0.025,
                    0.035,
                    marking,
                );
            }
        }
        if lane.warning || lane.submerged {
            let warning = if lane.submerged {
                [12, 24, 42]
            } else {
                frame.palette.beacon
            };
            DrawCube(
                vec3(5.0, -0.035, f32::from(lane.row)),
                10.8,
                0.04,
                0.08,
                color(warning),
            );
        }
        if tier >= QualityTier::High && lane.kind == super::super::traffic::LaneKind::River {
            for x in 0..12 {
                let phase = (frame.tick as f32 * 0.03 + x as f32).sin() * 0.18;
                DrawCube(
                    vec3(x as f32, -0.025 + phase * 0.005, f32::from(lane.row) + 0.36),
                    0.48,
                    0.018,
                    0.025,
                    color(frame.palette.horizon),
                );
            }
        }
    }
}

fn draw_docks(frame: &SceneFrame, tier: QualityTier) {
    for (index, dock) in frame.docks.iter().enumerate() {
        let base = if dock.active {
            frame.palette.beacon
        } else {
            frame.palette.bank
        };
        let x = f32::from(dock.x);
        let z = f32::from(dock.z);
        DrawCube(vec3(x, 0.16, z), 0.82, 0.24, 0.82, color(base));
        DrawCylinder(vec3(x, 0.54, z), 0.25, 0.36, 0.55, 8, color(base));
        if tier >= QualityTier::Medium {
            DrawSphere(
                vec3(
                    x,
                    0.96 + (frame.tick as f32 * 0.05 + index as f32).sin() * 0.08,
                    z,
                ),
                if dock.active { 0.24 } else { 0.14 },
                color(frame.palette.beacon),
            );
        }
    }
}

fn draw_water(frame: &SceneFrame, camera: Camera3D, water: WaterSurface<'_>) {
    water
        .program
        .prepare(frame, camera, water.reflection, water.size);
    BeginShaderMode(water.program.shader);
    for lane in frame
        .lanes
        .iter()
        .filter(|lane| lane.kind == super::super::traffic::LaneKind::River && !lane.submerged)
    {
        DrawCube(
            vec3(5.0, super::water::WATER_PLANE_Y, f32::from(lane.row)),
            f32::from(BOARD_COLUMNS),
            0.018,
            0.94,
            color(frame.palette.river),
        );
    }
    EndShaderMode();
}

fn draw_courier(frame: &SceneFrame, tier: QualityTier) {
    let pose = frame.courier;
    let center = vec3(pose.x, 0.45 + pose.lift, pose.z);
    DrawCube(
        center,
        if tier >= QualityTier::Medium {
            0.78
        } else {
            0.66
        },
        0.42,
        0.62,
        color(frame.palette.beacon),
    );
    if tier >= QualityTier::Medium {
        DrawCube(
            vec3(pose.x, center.y + 0.25, pose.z),
            0.42,
            0.14,
            0.44,
            Color::hex(0xe4f7ff),
        );
        DrawCube(
            vec3(pose.x + 0.39, center.y, pose.z),
            0.08,
            0.22,
            0.28,
            color(frame.palette.horizon),
        );
    }
    if tier >= QualityTier::Ultra {
        for side in [-1.0, 1.0] {
            DrawCylinder(
                vec3(pose.x + side * 0.25, center.y - 0.24, pose.z),
                0.09,
                0.09,
                0.24,
                6,
                Color::hex(0x7794a7),
            );
            DrawCube(
                vec3(pose.x + side * 0.42, center.y - 0.03, pose.z - 0.19),
                0.12,
                0.16,
                0.28,
                Color::hex(0x7794a7),
            );
        }
        DrawCube(
            vec3(pose.x - 0.31, center.y + 0.08, pose.z),
            0.08,
            0.2,
            0.32,
            Color::hex(0x7794a7),
        );
        DrawCube(
            vec3(pose.x + 0.16, center.y + 0.25, pose.z),
            0.19,
            0.035,
            0.42,
            Color::hex(0x85e9e1),
        );
    }
}

fn draw_sparks(frame: &SceneFrame, tier: QualityTier) {
    let limit = match tier {
        QualityTier::Low => 6,
        QualityTier::Medium => 12,
        QualityTier::High => 24,
        QualityTier::Ultra => 40,
    };
    for index in 0..limit {
        let phase = frame.tick as f32 * 0.035 + index as f32 * 1.71;
        let x = (index as f32 * 2.71 + phase.sin() * 0.32).rem_euclid(11.0);
        let z = 1.0 + (index as f32 * 3.17).rem_euclid(11.0);
        DrawCube(
            vec3(x, 0.16 + phase.cos().abs() * 0.12, z),
            0.035,
            0.035,
            0.035,
            color(frame.palette.beacon),
        );
    }
}
