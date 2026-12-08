use crate::gameplay::entities::{Direction, Position};
use raylib::*;

use super::super::QualityTier;
use super::{Meshes, Palette, tuning, world_position};

mod moth;

impl Meshes {
    pub fn draw_entities(
        &self,
        player: Position,
        heading: Direction,
        hunters: &[Position],
        lights: &[Position],
        gate: Position,
        gate_charge: u8,
        gate_open: bool,
        ribbon: Option<(Position, Direction, u8, f32)>,
        warden_plates: u8,
        tier: QualityTier,
        frame: u32,
        palette: Palette,
    ) {
        let (gx, gz) = world_position(gate);
        self.draw_gate(gx, gz, gate_charge, gate_open, frame, tier, palette);
        for (index, position) in lights.iter().enumerate() {
            let (x, z) = world_position(*position);
            self.draw_dew_light(x, z, frame, index as u32, tier, palette);
        }
        if let Some((origin, direction, length, life)) = ribbon {
            self.draw_ribbon(origin, direction, length, life, palette);
        }
        for (index, position) in hunters.iter().enumerate() {
            let (x, z) = world_position(*position);
            self.draw_dusk_sprite(x, z, index as u32, frame, tier, palette);
        }
        if warden_plates > 0 {
            self.draw_warden(gx, gz, warden_plates, frame, tier, palette);
        }
        let (x, z) = world_position(player);
        self.draw_moth(x, z, heading, frame, tier, palette);
    }

    fn draw_gate(
        &self,
        x: f32,
        z: f32,
        charge: u8,
        open: bool,
        frame: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        use tuning::{animation, geometry};

        let cylinder = self.detail_cylinder(tier);
        let sphere = self.detail_sphere(tier);
        let gap = if open {
            geometry::GATE_OPEN_GAP
        } else {
            geometry::CLOSED_GATE_GAP
        };
        let color = Color {
            a: tuning::fx::GATE_ALPHA,
            ..Color::hex(if open {
                palette.gate_open
            } else {
                palette.accent
            })
        };
        for side in [-1.0, 1.0] {
            self.draw_model(
                cylinder,
                vec3(
                    x + side * (geometry::GATE_POST_OFFSET + gap),
                    geometry::GATE_POST_HEIGHT * 0.5,
                    z,
                ),
                vec3(
                    geometry::GATE_POST_RADIUS,
                    geometry::GATE_POST_HEIGHT,
                    geometry::GATE_POST_RADIUS,
                ),
                color,
            );
        }
        self.draw_model(
            self.cube,
            vec3(x, geometry::GATE_HEADER_HEIGHT, z),
            vec3(
                geometry::GATE_HEADER_WIDTH,
                geometry::GATE_HEADER_THICKNESS,
                geometry::GATE_HEADER_DEPTH,
            ),
            color,
        );
        for index in 0..3 {
            let lit = index < charge as usize;
            let y = geometry::GATE_INDICATOR_BASE + index as f32 * geometry::GATE_INDICATOR_SPACING;
            self.draw_model(
                sphere,
                vec3(x, y, z - geometry::GATE_INDICATOR_DEPTH),
                vec3(
                    geometry::GATE_INDICATOR_RADIUS,
                    geometry::GATE_INDICATOR_RADIUS,
                    geometry::GATE_INDICATOR_RADIUS,
                ),
                Color::hex(if lit { palette.gate_open } else { palette.dim }),
            );
        }
        if charge > 0 && !open {
            let pulse = animation::GATE_PULSE_BASE
                + (frame as f32 * animation::GATE_PULSE_RATE).sin().abs()
                    * animation::GATE_PULSE_AMPLITUDE;
            self.draw_model(
                sphere,
                vec3(x, geometry::GATE_PULSE_HEIGHT, z),
                vec3(pulse, pulse, pulse),
                Color {
                    a: tuning::fx::GATE_PULSE_ALPHA,
                    ..Color::hex(palette.gate_open)
                },
            );
        }
    }

    fn draw_dew_light(
        &self,
        x: f32,
        z: f32,
        frame: u32,
        index: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        use tuning::{animation, geometry};

        let sphere = self.detail_sphere(tier);
        let phase =
            frame as f32 * animation::DEW_PHASE_RATE + index as f32 * animation::DEW_PHASE_OFFSET;
        let hover = animation::DEW_HOVER_BASE + phase.sin() * animation::DEW_HOVER_AMPLITUDE;
        let size = geometry::DEW_RADIUS_BASE + phase.cos().abs() * geometry::DEW_RADIUS_AMPLITUDE;
        self.draw_model(
            sphere,
            vec3(x, hover, z),
            vec3(size, size * geometry::DEW_HEIGHT_RATIO, size),
            Color::hex(palette.dew),
        );
        self.draw_model(
            sphere,
            vec3(x, hover, z),
            vec3(
                size * geometry::DEW_GLOW_SCALE,
                size * geometry::DEW_GLOW_SCALE,
                size * geometry::DEW_GLOW_SCALE,
            ),
            Color {
                a: tuning::fx::DEW_GLOW_ALPHA,
                ..Color::hex(palette.dew)
            },
        );
    }

    fn draw_ribbon(
        &self,
        origin: Position,
        direction: Direction,
        length: u8,
        life: f32,
        palette: Palette,
    ) {
        use tuning::{fx, geometry};

        let (x, z) = world_position(origin);
        let (dx, dz) = direction.delta();
        let length = length as f32;
        let center = vec3(
            x + dx as f32 * length * 0.5,
            geometry::RIBBON_CENTER_HEIGHT,
            z + dz as f32 * length * 0.5,
        );
        let dimensions = if dx == 0 {
            vec3(
                geometry::RIBBON_LATERAL_THICKNESS,
                geometry::RIBBON_THICKNESS,
                length,
            )
        } else {
            vec3(
                length,
                geometry::RIBBON_THICKNESS,
                geometry::RIBBON_LATERAL_THICKNESS,
            )
        };
        let color = Color {
            a: (fx::RIBBON_ALPHA_MAX * life.clamp(0.0, 1.0)) as u8,
            ..Color::hex(palette.ribbon)
        };
        self.draw_model(self.cube, center, dimensions, color);
        for end in [0.0, length] {
            self.draw_model(
                self.sphere,
                vec3(
                    x + dx as f32 * end,
                    geometry::RIBBON_CAP_HEIGHT,
                    z + dz as f32 * end,
                ),
                vec3(
                    geometry::RIBBON_CAP_RADIUS,
                    geometry::RIBBON_CAP_RADIUS,
                    geometry::RIBBON_CAP_RADIUS,
                ),
                color,
            );
        }
    }

    fn draw_dusk_sprite(
        &self,
        x: f32,
        z: f32,
        index: u32,
        frame: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        use tuning::{animation, fx, geometry};

        let phase = frame as f32 * animation::SPRITE_PHASE_RATE
            + index as f32 * animation::SPRITE_PHASE_OFFSET;
        let y = animation::SPRITE_HOVER_BASE + phase.sin() * animation::SPRITE_HOVER_AMPLITUDE;
        self.draw_model(
            self.sphere,
            vec3(x, y, z),
            vec3(
                geometry::SPRITE_BODY_WIDTH,
                geometry::SPRITE_BODY_HEIGHT,
                geometry::SPRITE_BODY_WIDTH,
            ),
            Color::hex(palette.sprite),
        );
        for side in [-1.0, 1.0] {
            let wing = Color {
                a: fx::SPRITE_WING_ALPHA,
                ..Color::hex(palette.sprite_wing)
            };
            self.draw_model(
                self.cube,
                vec3(
                    x + side * geometry::SPRITE_WING_OFFSET,
                    y + geometry::SPRITE_WING_HEIGHT,
                    z,
                ),
                vec3(
                    geometry::SPRITE_WING_LENGTH,
                    geometry::SPRITE_WING_THICKNESS,
                    if tier == QualityTier::Low {
                        geometry::SPRITE_WING_LOW_SPAN
                    } else {
                        geometry::SPRITE_WING_HIGH_SPAN
                    },
                ),
                wing,
            );
        }
        self.draw_model(
            self.detail_sphere(tier),
            vec3(x, y + geometry::SPRITE_EYE_HEIGHT, z),
            vec3(
                geometry::SPRITE_EYE_RADIUS,
                geometry::SPRITE_EYE_RADIUS,
                geometry::SPRITE_EYE_RADIUS,
            ),
            Color::hex(palette.accent),
        );
    }

    fn draw_warden(
        &self,
        x: f32,
        z: f32,
        plates: u8,
        frame: u32,
        tier: QualityTier,
        palette: Palette,
    ) {
        use tuning::{animation, geometry};

        let bob = animation::WARDEN_BOB_BASE
            + (frame as f32 * animation::WARDEN_BOB_RATE).sin() * animation::WARDEN_BOB_AMPLITUDE;
        self.draw_model(
            self.detail_sphere(tier),
            vec3(x, bob, z - geometry::WARDEN_BODY_OFFSET),
            vec3(
                geometry::WARDEN_BODY_WIDTH,
                geometry::WARDEN_BODY_HEIGHT,
                geometry::WARDEN_BODY_DEPTH,
            ),
            Color::hex(palette.warden),
        );
        for index in 0..3 {
            let active = index < plates;
            let angle = (index as f32 - geometry::WARDEN_PLATE_CENTER_INDEX)
                * geometry::WARDEN_PLATE_SPACING;
            let plate = if active { palette.accent } else { palette.dim };
            self.draw_model(
                self.cube,
                vec3(
                    x + angle,
                    bob + geometry::WARDEN_PLATE_HEIGHT,
                    z - geometry::WARDEN_PLATE_OFFSET,
                ),
                vec3(
                    geometry::WARDEN_PLATE_WIDTH,
                    geometry::WARDEN_PLATE_THICKNESS,
                    geometry::WARDEN_PLATE_DEPTH,
                ),
                Color::hex(plate),
            );
        }
        self.draw_model(
            self.detail_sphere(tier),
            vec3(
                x,
                bob + geometry::WARDEN_EYE_HEIGHT,
                z - geometry::WARDEN_BODY_OFFSET,
            ),
            vec3(
                geometry::WARDEN_EYE_RADIUS,
                geometry::WARDEN_EYE_RADIUS,
                geometry::WARDEN_EYE_RADIUS,
            ),
            Color::hex(palette.dew),
        );
    }
}
