use crate::gameplay::entities::Direction;
use crate::visuals::QualityTier;
use raylib::*;

use super::super::{Meshes, Palette, tuning};

impl Meshes {
    pub(super) fn draw_moth(
        &self,
        x: f32,
        z: f32,
        heading: Direction,
        frame: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        use tuning::animation;

        let (dx, dz) = heading.delta();
        let yaw = (-(dz as f32)).atan2(dx as f32).to_degrees();
        let bob = animation::MOTH_BOB_BASE
            + (frame as f32 * animation::MOTH_BOB_RATE).sin() * animation::MOTH_BOB_AMPLITUDE;
        let wing = (frame as f32 * animation::MOTH_WING_RATE).sin()
            * if tier == QualityTier::Ultra {
                animation::MOTH_ULTRA_WING_ANGLE
            } else {
                animation::MOTH_WING_ANGLE
            };
        rlPushMatrix();
        rlTranslatef(x, bob, z);
        rlRotatef(yaw, 0.0, 1.0, 0.0);
        self.draw_moth_body(tier, palette);
        self.draw_moth_wings(wing, tier, palette);
        if tier == QualityTier::Ultra {
            self.draw_moth_antennae(palette);
        }
        rlPopMatrix();
    }

    fn draw_moth_body(&self, tier: QualityTier, palette: Palette) {
        use tuning::geometry;

        let sphere = self.detail_sphere(tier);
        self.draw_model(
            sphere,
            vec3(0.0, 0.0, 0.0),
            vec3(
                geometry::MOTH_BODY_WIDTH,
                geometry::MOTH_BODY_HEIGHT,
                geometry::MOTH_BODY_LENGTH,
            ),
            Color::hex(palette.moth),
        );
        self.draw_model(
            sphere,
            vec3(geometry::MOTH_EYE_OFFSET, geometry::MOTH_EYE_HEIGHT, 0.0),
            vec3(
                geometry::MOTH_EYE_RADIUS,
                geometry::MOTH_EYE_RADIUS,
                geometry::MOTH_EYE_RADIUS,
            ),
            Color::hex(palette.dew),
        );
        self.draw_model(
            sphere,
            vec3(-0.04, 0.12, 0.0),
            vec3(0.15, 0.15, 0.15),
            Color::hex(palette.gate_open),
        );
    }

    fn draw_moth_wings(&self, wing: f32, tier: QualityTier, palette: Palette) {
        use tuning::{fx, geometry};

        for side in [-1.0, 1.0] {
            rlPushMatrix();
            rlTranslatef(
                geometry::MOTH_WING_ROOT_X,
                geometry::MOTH_WING_ROOT_Y,
                side * geometry::MOTH_WING_ROOT_Z,
            );
            rlRotatef(wing * side, 1.0, 0.0, 0.0);
            self.draw_model(
                self.cube,
                vec3(
                    geometry::MOTH_WING_CENTER_X,
                    0.0,
                    side * geometry::MOTH_WING_CENTER_Z,
                ),
                vec3(
                    geometry::MOTH_WING_LENGTH,
                    geometry::MOTH_WING_THICKNESS,
                    if tier == QualityTier::Low {
                        geometry::MOTH_WING_LOW_SPAN
                    } else {
                        geometry::MOTH_WING_HIGH_SPAN
                    },
                ),
                Color {
                    a: fx::MOTH_WING_ALPHA,
                    ..Color::hex(palette.wing)
                },
            );
            if tier != QualityTier::Low {
                self.draw_model(
                    self.detail_sphere(tier),
                    vec3(
                        geometry::MOTH_WING_TIP_X,
                        geometry::MOTH_WING_TIP_Y,
                        side * geometry::MOTH_WING_TIP_Z,
                    ),
                    vec3(
                        geometry::MOTH_WING_TIP_WIDTH,
                        geometry::MOTH_WING_TIP_THICKNESS,
                        geometry::MOTH_WING_TIP_LENGTH,
                    ),
                    Color {
                        a: fx::MOTH_WING_TIP_ALPHA,
                        ..Color::hex(palette.accent)
                    },
                );
            }
            rlPopMatrix();
        }
        if tier == QualityTier::Ultra {
            for side in [-1.0, 1.0] {
                self.draw_model(
                    self.detail_sphere(tier),
                    vec3(-0.2, 0.0, side * 0.45),
                    vec3(0.16, 0.045, 0.21),
                    Color::hex(palette.accent),
                );
            }
        }
    }

    fn draw_moth_antennae(&self, palette: Palette) {
        use tuning::geometry;

        self.draw_model(
            self.detail_cylinder(QualityTier::Ultra),
            vec3(geometry::MOTH_ANTENNA_X, geometry::MOTH_ANTENNA_BASE_Y, 0.0),
            vec3(
                geometry::MOTH_ANTENNA_RADIUS,
                geometry::MOTH_ANTENNA_HEIGHT,
                geometry::MOTH_ANTENNA_RADIUS,
            ),
            Color::hex(palette.frame),
        );
        self.draw_model(
            self.detail_sphere(QualityTier::Ultra),
            vec3(
                geometry::MOTH_ANTENNA_TIP_X,
                geometry::MOTH_ANTENNA_TIP_Y,
                0.0,
            ),
            vec3(
                geometry::MOTH_ANTENNA_TIP_RADIUS,
                geometry::MOTH_ANTENNA_TIP_RADIUS,
                geometry::MOTH_ANTENNA_TIP_RADIUS,
            ),
            Color::hex(palette.dew),
        );
    }
}
