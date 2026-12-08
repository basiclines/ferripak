use crate::gameplay::stages::{BOARD_COLUMNS, BOARD_ROWS, Board};
use raylib::*;

use super::super::QualityTier;
use super::{Meshes, Palette, tuning};

impl Meshes {
    pub fn draw_board(&self, board: &Board, tier: QualityTier, frame: u32, palette: Palette) {
        use tuning::world;

        let alpha = if matches!(tier, QualityTier::High | QualityTier::Ultra) {
            world::FLOOR_ALPHA
        } else {
            world::OPAQUE_ALPHA
        };
        self.draw_model(
            self.plane,
            vec3(0.0, 0.0, 0.0),
            vec3(BOARD_COLUMNS as f32, 1.0, BOARD_ROWS as f32),
            Color {
                a: alpha,
                ..Color::hex(palette.floor)
            },
        );

        for y in 0..BOARD_ROWS {
            for x in 0..BOARD_COLUMNS {
                let wx = x as f32 - (BOARD_COLUMNS as f32 - 1.0) * 0.5;
                let wz = y as f32 - (BOARD_ROWS as f32 - 1.0) * 0.5;
                if board.is_wall(x as i32, y as i32) {
                    self.draw_hedge(wx, wz, (x + y) % 2 == 0, tier, palette);
                }
            }
        }

        let grid_color = Color {
            a: world::GRID_ALPHA,
            ..Color::hex(palette.grid)
        };
        for row in 0..=BOARD_ROWS {
            self.draw_model(
                self.cube,
                vec3(
                    0.0,
                    world::GRID_HEIGHT,
                    row as f32 - BOARD_ROWS as f32 * 0.5,
                ),
                vec3(
                    BOARD_COLUMNS as f32,
                    world::GRID_THICKNESS,
                    world::GRID_THICKNESS,
                ),
                grid_color,
            );
        }
        for column in 0..=BOARD_COLUMNS {
            self.draw_model(
                self.cube,
                vec3(
                    column as f32 - BOARD_COLUMNS as f32 * 0.5,
                    world::GRID_HEIGHT,
                    0.0,
                ),
                vec3(
                    world::GRID_THICKNESS,
                    world::GRID_THICKNESS,
                    BOARD_ROWS as f32,
                ),
                grid_color,
            );
        }
        self.draw_glasshouse(tier, frame, palette);
    }

    fn draw_hedge(&self, x: f32, z: f32, alternate: bool, tier: QualityTier, palette: Palette) {
        use tuning::world;

        let shade = if alternate {
            palette.hedge
        } else {
            palette.hedge_light
        };
        self.draw_model(
            self.cube,
            vec3(x, world::HEDGE_CENTER_HEIGHT, z),
            vec3(world::HEDGE_WIDTH, world::HEDGE_HEIGHT, world::HEDGE_WIDTH),
            Color::hex(shade),
        );
        if tier != QualityTier::Low {
            self.draw_model(
                self.cube,
                vec3(x, world::HEDGE_CROWN_HEIGHT, z),
                vec3(
                    world::HEDGE_CROWN_WIDTH,
                    world::HEDGE_CROWN_THICKNESS,
                    world::HEDGE_CROWN_WIDTH,
                ),
                Color::hex(palette.accent),
            );
        }
    }

    fn draw_glasshouse(&self, tier: QualityTier, frame: u32, palette: Palette) {
        use tuning::world;

        let pulse = world::GLASSHOUSE_PULSE_BASE
            + (frame as f32 * world::GLASSHOUSE_PULSE_RATE).sin().abs()
                * world::GLASSHOUSE_PULSE_AMPLITUDE;
        let beam = Color {
            a: world::GLASSHOUSE_FRAME_ALPHA,
            ..Color::hex(palette.frame)
        };
        for x in [-world::GLASSHOUSE_CORNER_X, world::GLASSHOUSE_CORNER_X] {
            for z in [-world::GLASSHOUSE_CORNER_Z, world::GLASSHOUSE_CORNER_Z] {
                self.draw_model(
                    self.detail_cylinder(tier),
                    vec3(x, world::GLASSHOUSE_POST_CENTER_HEIGHT, z),
                    vec3(
                        world::GLASSHOUSE_POST_RADIUS,
                        world::GLASSHOUSE_POST_HEIGHT,
                        world::GLASSHOUSE_POST_RADIUS,
                    ),
                    beam,
                );
                self.draw_model(
                    self.detail_sphere(tier),
                    vec3(x, world::GLASSHOUSE_CAP_HEIGHT, z),
                    vec3(
                        world::GLASSHOUSE_CAP_WIDTH,
                        world::GLASSHOUSE_CAP_HEIGHT_SCALE,
                        world::GLASSHOUSE_CAP_WIDTH,
                    ),
                    Color {
                        a: 230,
                        ..Color::hex(palette.accent)
                    },
                );
            }
        }
        for z in [-world::GLASSHOUSE_CORNER_Z, world::GLASSHOUSE_CORNER_Z] {
            self.draw_model(
                self.cube,
                vec3(0.0, world::GLASSHOUSE_BEAM_HEIGHT, z),
                vec3(
                    world::GLASSHOUSE_BEAM_SPAN,
                    world::GLASSHOUSE_BEAM_THICKNESS,
                    world::GLASSHOUSE_BEAM_THICKNESS,
                ),
                beam,
            );
        }
        for x in [-world::GLASSHOUSE_CORNER_X, world::GLASSHOUSE_CORNER_X] {
            self.draw_model(
                self.cube,
                vec3(x, world::GLASSHOUSE_BEAM_HEIGHT, 0.0),
                vec3(
                    world::GLASSHOUSE_BEAM_THICKNESS,
                    world::GLASSHOUSE_BEAM_THICKNESS,
                    world::GLASSHOUSE_BEAM_DEPTH,
                ),
                beam,
            );
        }
        if tier != QualityTier::Low {
            self.draw_rib_lights(pulse, palette);
        }
        if tier == QualityTier::Ultra {
            self.draw_garden_props(palette);
        }
    }

    fn draw_rib_lights(&self, pulse: f32, palette: Palette) {
        use tuning::world;

        for side in [-1.0, 1.0] {
            let color = Color {
                a: (world::GLASSHOUSE_RIB_ALPHA * pulse) as u8,
                ..Color::hex(palette.accent)
            };
            self.draw_model(
                self.cube,
                vec3(
                    side * world::GLASSHOUSE_RIB_X,
                    world::GLASSHOUSE_RIB_HEIGHT,
                    0.0,
                ),
                vec3(
                    world::GLASSHOUSE_RIB_THICKNESS,
                    world::GLASSHOUSE_RIB_SIZE_HEIGHT,
                    world::GLASSHOUSE_RIB_SPAN,
                ),
                color,
            );
        }
    }

    fn draw_garden_props(&self, palette: Palette) {
        use tuning::world;
        let tier = QualityTier::Ultra;

        for side in [-1.0, 1.0] {
            for offset in world::GARDEN_PROP_OFFSETS {
                self.draw_model(
                    self.detail_cylinder(tier),
                    vec3(
                        side * world::GARDEN_STEM_X,
                        world::GARDEN_STEM_HEIGHT,
                        offset,
                    ),
                    vec3(
                        world::GARDEN_STEM_RADIUS,
                        world::GARDEN_STEM_LENGTH,
                        world::GARDEN_STEM_RADIUS,
                    ),
                    Color {
                        a: world::GARDEN_STEM_ALPHA,
                        ..Color::hex(palette.plant)
                    },
                );
                self.draw_model(
                    self.detail_sphere(tier),
                    vec3(
                        side * world::GARDEN_LEAF_X,
                        world::GARDEN_LEAF_HEIGHT,
                        offset,
                    ),
                    vec3(
                        world::GARDEN_LEAF_WIDTH,
                        world::GARDEN_LEAF_THICKNESS,
                        world::GARDEN_LEAF_LENGTH,
                    ),
                    Color {
                        a: world::GARDEN_PROP_ALPHA,
                        ..Color::hex(palette.plant)
                    },
                );
            }
        }
    }
}
