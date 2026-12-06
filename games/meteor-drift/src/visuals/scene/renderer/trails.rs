use raylib::*;

use crate::gameplay::physics::shortest_wrapped_delta;
use crate::gameplay::state::SHOT_CAPACITY;
use crate::gameplay::{GameMode, GameSnapshot, Shot};

use super::world;

#[derive(Clone, Copy, Default)]
struct ShotPoint {
    id: u32,
    x: i32,
    y: i32,
}

#[derive(Clone, Copy)]
struct ShotFrame {
    points: [Option<ShotPoint>; SHOT_CAPACITY],
    len: usize,
}

impl Default for ShotFrame {
    fn default() -> Self {
        Self {
            points: [None; SHOT_CAPACITY],
            len: 0,
        }
    }
}

impl ShotFrame {
    fn capture(snapshot: &GameSnapshot) -> Self {
        let mut frame = Self::default();
        for shot in &snapshot.shots {
            frame.points[frame.len] = Some(ShotPoint {
                id: shot.id,
                x: shot.x,
                y: shot.y,
            });
            frame.len += 1;
        }
        frame
    }

    fn find(&self, id: u32) -> Option<ShotPoint> {
        self.points[..self.len]
            .iter()
            .flatten()
            .find(|point| point.id == id)
            .copied()
    }
}

pub(super) struct MotionTrails {
    older: ShotFrame,
    previous: ShotFrame,
    older_skiff: Option<(i32, i32)>,
    previous_skiff: Option<(i32, i32)>,
}

impl MotionTrails {
    pub(super) fn new() -> Self {
        Self {
            older: ShotFrame::default(),
            previous: ShotFrame::default(),
            older_skiff: None,
            previous_skiff: None,
        }
    }

    pub(super) fn update(&mut self, snapshot: &GameSnapshot) {
        if snapshot.mode != GameMode::Playing {
            *self = Self::new();
            return;
        }
        self.older = self.previous;
        self.previous = ShotFrame::capture(snapshot);
        self.older_skiff = self.previous_skiff;
        self.previous_skiff = Some((snapshot.skiff.x, snapshot.skiff.y));
    }

    pub(super) fn draw_shot(&self, shot: &Shot, tint: u32) {
        let Some(previous) = self.previous.find(shot.id) else {
            self.velocity_fallback(shot, tint);
            return;
        };
        let color = Color::hex(tint);
        let current = (world(shot.x), world(shot.y));
        let previous_position = (
            wrapped_near(shot.x, previous.x),
            wrapped_near(shot.y, previous.y),
        );
        BeginBlendMode(BLEND_ALPHA);
        DrawLine3D(
            vec3(current.0, 0.18, current.1),
            vec3(previous_position.0, 0.18, previous_position.1),
            Color { a: 165, ..color },
        );
        if let Some(older) = self.older.find(shot.id) {
            let older_position = (
                previous_position.0 + world(shortest_wrapped_delta(previous.x, older.x)),
                previous_position.1 + world(shortest_wrapped_delta(previous.y, older.y)),
            );
            DrawLine3D(
                vec3(previous_position.0, 0.18, previous_position.1),
                vec3(older_position.0, 0.18, older_position.1),
                Color { a: 80, ..color },
            );
        }
        EndBlendMode();
    }

    pub(super) fn draw_thruster(&self, snapshot: &GameSnapshot) {
        let skiff = &snapshot.skiff;
        let speed = world(skiff.vx).hypot(world(skiff.vy));
        if speed < 0.012 {
            return;
        }
        let heading = f32::from(skiff.heading) / 65_536.0 * std::f32::consts::TAU;
        let exhaust = |position: (f32, f32)| {
            (
                position.0 - heading.cos() * 0.55,
                position.1 - heading.sin() * 0.55,
            )
        };
        let current_position = (world(skiff.x), world(skiff.y));
        let current = exhaust(current_position);
        let Some(previous_raw) = self.previous_skiff else {
            return;
        };
        let previous_position = (
            wrapped_near(skiff.x, previous_raw.0),
            wrapped_near(skiff.y, previous_raw.1),
        );
        let previous = exhaust(previous_position);
        BeginBlendMode(BLEND_ALPHA);
        DrawLine3D(
            vec3(current.0, 0.48, current.1),
            vec3(previous.0, 0.48, previous.1),
            Color {
                a: 175,
                ..Color::hex(0xff9a5c)
            },
        );
        if let Some(older_raw) = self.older_skiff {
            let older_position = (
                previous_position.0 + world(shortest_wrapped_delta(previous_raw.0, older_raw.0)),
                previous_position.1 + world(shortest_wrapped_delta(previous_raw.1, older_raw.1)),
            );
            let older = exhaust(older_position);
            DrawLine3D(
                vec3(previous.0, 0.48, previous.1),
                vec3(older.0, 0.48, older.1),
                Color {
                    a: 80,
                    ..Color::hex(0x72f2e7)
                },
            );
        }
        EndBlendMode();
    }

    fn velocity_fallback(&self, shot: &Shot, tint: u32) {
        let x = world(shot.x);
        let z = world(shot.y);
        DrawLine3D(
            vec3(x, 0.18, z),
            vec3(x - world(shot.vx) * 4.0, 0.18, z - world(shot.vy) * 4.0),
            Color {
                a: 105,
                ..Color::hex(tint)
            },
        );
    }
}

fn wrapped_near(current: i32, previous: i32) -> f32 {
    world(current) + world(shortest_wrapped_delta(current, previous))
}
