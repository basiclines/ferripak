use std::f32::consts::TAU;

use raylib::*;

pub(super) fn draw_ring(radius: f32, width: f32, segments: usize, color: Color) {
    draw_ring_at(0.0, 0.0, radius, width, segments, color);
}

pub(super) fn draw_ring_at(x: f32, z: f32, radius: f32, width: f32, segments: usize, color: Color) {
    for step in 0..segments {
        let a = step as f32 / segments as f32 * TAU;
        let b = (step + 1) as f32 / segments as f32 * TAU;
        let alpha = color.a.saturating_sub((width * 50.0) as u8);
        DrawLine3D(
            vec3(x + a.cos() * radius, 0.14, z + a.sin() * radius),
            vec3(x + b.cos() * radius, 0.14, z + b.sin() * radius),
            Color { a: alpha, ..color },
        );
    }
}

pub(super) fn draw_vertical_ring(x: f32, z: f32, radius: f32, segments: usize, color: Color) {
    for step in 0..segments {
        let a = step as f32 / segments as f32 * TAU;
        let b = (step + 1) as f32 / segments as f32 * TAU;
        DrawLine3D(
            vec3(x, 0.55 + a.cos() * radius, z + a.sin() * radius),
            vec3(x, 0.55 + b.cos() * radius, z + b.sin() * radius),
            color,
        );
    }
}
