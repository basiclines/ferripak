use crate::gameplay::stages::{BOARD_COLUMNS, BOARD_ROWS, Board};
use raylib::*;

use super::{Meshes, Palette, QualityTier};

impl Meshes {
    pub fn draw_board(&self, board: &Board, tier: QualityTier, frame: u32, palette: Palette) {
        let alpha = if matches!(tier, QualityTier::High | QualityTier::Ultra) {
            178
        } else {
            255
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
            a: 42,
            ..Color::hex(palette.grid)
        };
        for row in 0..=BOARD_ROWS {
            self.draw_model(
                self.cube,
                vec3(0.0, 0.014, row as f32 - BOARD_ROWS as f32 * 0.5),
                vec3(BOARD_COLUMNS as f32, 0.012, 0.012),
                grid_color,
            );
        }
        for column in 0..=BOARD_COLUMNS {
            self.draw_model(
                self.cube,
                vec3(column as f32 - BOARD_COLUMNS as f32 * 0.5, 0.014, 0.0),
                vec3(0.012, 0.012, BOARD_ROWS as f32),
                grid_color,
            );
        }
        self.draw_glasshouse(tier, frame, palette);
    }

    fn draw_hedge(&self, x: f32, z: f32, alternate: bool, tier: QualityTier, palette: Palette) {
        let shade = if alternate {
            palette.hedge
        } else {
            palette.hedge_light
        };
        self.draw_model(
            self.cube,
            vec3(x, 0.28, z),
            vec3(0.9, 0.56, 0.9),
            Color::hex(shade),
        );
        if tier != QualityTier::Low {
            self.draw_model(
                self.cube,
                vec3(x, 0.59, z),
                vec3(0.66, 0.035, 0.66),
                Color::hex(palette.accent),
            );
        }
    }

    fn draw_glasshouse(&self, tier: QualityTier, frame: u32, palette: Palette) {
        let pulse = 0.72 + (frame as f32 * 0.025).sin().abs() * 0.28;
        let beam = Color {
            a: 220,
            ..Color::hex(palette.frame)
        };
        for x in [-12.0, 12.0] {
            for z in [-11.0, 11.0] {
                self.draw_model(self.cylinder, vec3(x, 1.2, z), vec3(0.16, 2.4, 0.16), beam);
                self.draw_model(
                    self.sphere,
                    vec3(x, 2.46, z),
                    vec3(0.28, 0.18, 0.28),
                    Color {
                        a: 230,
                        ..Color::hex(palette.accent)
                    },
                );
            }
        }
        for z in [-11.0, 11.0] {
            self.draw_model(self.cube, vec3(0.0, 2.34, z), vec3(24.0, 0.16, 0.16), beam);
        }
        for x in [-12.0, 12.0] {
            self.draw_model(self.cube, vec3(x, 2.34, 0.0), vec3(0.16, 0.16, 22.0), beam);
        }
        if tier != QualityTier::Low {
            self.draw_rib_lights(pulse, palette);
        }
        if tier == QualityTier::Ultra {
            self.draw_garden_props(palette);
        }
    }

    fn draw_rib_lights(&self, pulse: f32, palette: Palette) {
        for side in [-1.0, 1.0] {
            let color = Color {
                a: (90.0 * pulse) as u8,
                ..Color::hex(palette.accent)
            };
            self.draw_model(
                self.cube,
                vec3(side * 12.0, 1.25, 0.0),
                vec3(0.025, 2.2, 20.0),
                color,
            );
        }
    }

    fn draw_garden_props(&self, palette: Palette) {
        for side in [-1.0, 1.0] {
            for offset in [-7.0, -3.5, 0.0, 3.5, 7.0] {
                self.draw_model(
                    self.cylinder,
                    vec3(side * 11.75, 0.35, offset),
                    vec3(0.07, 0.7, 0.07),
                    Color {
                        a: 210,
                        ..Color::hex(palette.plant)
                    },
                );
                self.draw_model(
                    self.sphere,
                    vec3(side * 11.4, 0.66, offset),
                    vec3(0.36, 0.14, 0.22),
                    Color {
                        a: 205,
                        ..Color::hex(palette.plant)
                    },
                );
            }
        }
    }
}
