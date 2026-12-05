use raylib::*;

use super::super::traffic::{MovingMesh, MovingObject};
use super::{LightingProgram, QualityTier, SceneFrame, color};

pub(super) fn draw_objects(frame: &SceneFrame, tier: QualityTier, lighting: &LightingProgram) {
    for object in &frame.objects {
        if !object.submerged {
            lighting.set_object_emission(frame.palette.beacon, object.emissive);
            draw_object(frame, object, tier);
        }
    }
    lighting.set_object_emission(frame.palette.beacon, false);
}

fn draw_object(frame: &SceneFrame, object: &MovingObject, tier: QualityTier) {
    let river = object.lane >= 7 && object.lane <= 11;
    let body = if object.emissive || object.kind == MovingMesh::Icebreaker {
        frame.palette.beacon
    } else if river {
        frame.palette.bank
    } else {
        [190, 202, 207]
    };
    let length = object.width;
    let height = if tier >= QualityTier::Ultra {
        0.62
    } else {
        0.44
    };
    let y = if river { 0.3 } else { 0.34 };

    DrawCube(
        vec3(object.x, y, object.z),
        length,
        height,
        0.48,
        color(body),
    );
    if tier >= QualityTier::Medium {
        draw_medium_details(frame, object, river, height, y);
    }
    if tier >= QualityTier::Ultra {
        draw_ultra_details(frame, object, length, height, y);
    }
    if tier >= QualityTier::High && object.emissive {
        draw_emissive_highlight(frame, object, y);
    }
}

pub(super) fn draw_reflections(frame: &SceneFrame, tier: QualityTier, lighting: &LightingProgram) {
    for object in frame
        .objects
        .iter()
        .filter(|object| (7..=11).contains(&object.lane) && !object.submerged)
    {
        lighting.set_object_emission(frame.palette.beacon, object.emissive);
        draw_object(frame, object, tier);
    }
    lighting.set_object_emission(frame.palette.beacon, false);
}

fn draw_medium_details(
    frame: &SceneFrame,
    object: &MovingObject,
    river: bool,
    height: f32,
    y: f32,
) {
    DrawCube(
        vec3(object.x, y + height * 0.54, object.z),
        object.width * 0.72,
        height * 0.42,
        0.34,
        color(if river {
            frame.palette.horizon
        } else {
            [84, 125, 147]
        }),
    );
    DrawCube(
        vec3(object.x, y + height * 0.2, object.z - 0.27),
        object.width * 0.34,
        0.07,
        0.035,
        color(frame.palette.beacon),
    );
}

fn draw_ultra_details(frame: &SceneFrame, object: &MovingObject, length: f32, height: f32, y: f32) {
    for side in [-1.0, 1.0] {
        DrawCube(
            vec3(
                object.x + side * length * 0.28,
                y + height * 0.02,
                object.z + 0.24,
            ),
            length * 0.28,
            0.09,
            0.08,
            color(frame.palette.beacon),
        );
    }
    DrawCube(
        vec3(object.x, y + height * 0.88, object.z),
        length * 0.3,
        0.04,
        0.18,
        Color::hex(0xe4f7ff),
    );
    DrawCube(
        vec3(object.x - length * 0.3, y + height * 0.12, object.z),
        length * 0.16,
        0.16,
        0.42,
        Color::hex(0x637b8a),
    );
    if object.kind == MovingMesh::ServiceDrone {
        DrawCylinder(
            vec3(object.x, y + 0.42, object.z),
            0.24,
            0.16,
            0.12,
            8,
            color(frame.palette.beacon),
        );
    }
}

fn draw_emissive_highlight(frame: &SceneFrame, object: &MovingObject, y: f32) {
    DrawSphere(
        vec3(object.x, y + 0.42, object.z),
        0.12,
        color(frame.palette.beacon),
    );
}
