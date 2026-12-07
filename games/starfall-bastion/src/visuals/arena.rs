use crate::gameplay::GameSnapshot;
use raylib::*;

use super::{QualityTier, meshes::Meshes, scene::Palette};

pub(super) fn draw_stars(frame: u32, palette: Palette) {
    for index in 0..28u32 {
        let x = ((index.wrapping_mul(73) % 29) as f32 - 14.0) * 0.85;
        let z = -18.0 + (index.wrapping_mul(41) % 35) as f32;
        let flicker = ((frame / 18 + index * 7) % 5) as f32 * 0.07;
        let color = if index % 4 == 0 {
            palette.solar
        } else {
            0x8db5df
        };
        DrawSphere(
            vec3(x, 5.0 + flicker, z),
            0.035 + flicker * 0.08,
            Color::hex(color),
        );
    }
}

pub(super) fn draw_architecture(meshes: &Meshes, frame: u32, palette: Palette, tier: QualityTier) {
    let pulse = 0.45 + ((frame as f32 * 0.025).sin() * 0.5 + 0.5) * 0.25;
    for side in [-1.0, 1.0] {
        meshes.block(
            vec3(side * 8.0, 0.8, 2.0),
            vec3(0.58, 2.8, 31.0),
            Color::hex(0x1b2b3d),
        );
        for index in 0..6 {
            let z = -10.0 + index as f32 * 4.8;
            let color = if index % 2 == 0 {
                palette.solar
            } else {
                palette.void
            };
            meshes.block(
                vec3(side * 7.68, 0.9, z),
                vec3(0.06, 1.6, 0.12),
                Color::hex(color),
            );
        }
    }
    for index in 0..9 {
        let x = -7.0 + index as f32 * 1.75;
        meshes.block(
            vec3(x, -0.24, 13.7),
            vec3(0.11, 0.36, 0.18),
            Color::hex(palette.bastion),
        );
    }
    meshes.block(
        vec3(0.0, -0.83, 0.0),
        vec3(16.2, 0.54, 32.3),
        Color::hex(0x111d2a),
    );
    meshes.block(
        vec3(0.0, 6.2, 20.0),
        vec3(25.0, 0.08, 0.08),
        Color {
            a: 90,
            ..Color::hex(palette.solar)
        },
    );
    if tier == QualityTier::Ultra {
        meshes.set_emissive([pulse * 0.12, pulse * 0.07, pulse * 0.025]);
        for x in [-6.0, -3.0, 0.0, 3.0, 6.0] {
            meshes.block(
                vec3(x, 0.06, 14.1),
                vec3(0.16, 0.75, 0.2),
                Color::hex(palette.bastion),
            );
        }
        meshes.set_emissive([0.0; 3]);
    }
}

pub(super) fn draw_shield(
    meshes: &Meshes,
    game: &GameSnapshot,
    palette: Palette,
    tier: QualityTier,
) {
    for row in 0..5 {
        for column in 0..7 {
            let integrity = game.entities.shield[row * 7 + column];
            if integrity == 0 {
                continue;
            }
            let x = (column as f32 - 3.0) * 1.9;
            let z = 8.0 + row as f32 * 1.25;
            let y = 0.12 + (integrity as f32 - 1.0) * 0.05;
            let tint = if integrity == 2 {
                palette.bastion
            } else {
                0x687687
            };
            meshes.block(vec3(x, y, z), vec3(1.66, 0.62, 1.02), Color::hex(tint));
            if tier == QualityTier::Ultra {
                meshes.block(
                    vec3(x, y + 0.34, z),
                    vec3(1.3, 0.045, 0.045),
                    Color::hex(palette.solar),
                );
                meshes.draw_shadow(x, z, 1.5, 0.62);
            }
        }
    }
    meshes.set_emissive([0.0; 3]);
}
