#[cfg(not(target_arch = "wasm32"))]
use super::FxQuality;
#[cfg(not(target_arch = "wasm32"))]
use crate::fx_audio::camera::CameraMode;
#[cfg(not(target_arch = "wasm32"))]
use crate::gameplay::GameSnapshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudPanel {
    Score,
    Controls,
    Status,
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use std::ffi::CString;

    use raylib::*;

    use crate::gameplay::{GameMode, GameSnapshot, Gravity, Shard};

    use super::super::FxQuality;
    use crate::fx_audio::camera::CameraMode;

    const INK: Color = Color::hex(0xe9f3f5);
    const DIM: Color = Color::hex(0x9bb3bd);
    const PANEL: Color = Color::hex(0x08131e);

    pub fn draw(
        snapshot: &GameSnapshot,
        requested: FxQuality,
        active: FxQuality,
        reduced_motion: bool,
        camera_mode: CameraMode,
        flash_alpha: u8,
    ) {
        let (width, height) = (screen_width(), screen_height());
        let scale = ((width / 640).min(height / 360)).clamp(1, 4);
        let margin = 16 * scale;
        let footer_height = 42 * scale;
        let accent = accent(snapshot.stage);
        draw_bands(width, height, scale, footer_height, accent);
        draw_flash(width, height, flash_alpha, accent);
        draw_heading(requested, active, margin, scale, accent);
        draw_stats(snapshot, width, scale, camera_mode);
        draw_footer(
            snapshot,
            height,
            footer_height,
            margin,
            scale,
            accent,
            reduced_motion,
        );
        draw_previews(snapshot, width, scale, accent);
        draw_status(snapshot.mode, width, height, scale, accent);
    }

    fn draw_bands(width: i32, height: i32, scale: i32, footer: i32, accent: Color) {
        let header = 54 * scale;
        DrawRectangle(0, 0, width, header, Color { a: 226, ..PANEL });
        DrawRectangle(0, header, width, 2 * scale, accent);
        DrawRectangle(0, height - footer, width, footer, Color { a: 232, ..PANEL });
        DrawRectangle(0, height - footer, width, scale, Color { a: 200, ..accent });
    }

    fn draw_flash(width: i32, height: i32, alpha: u8, accent: Color) {
        if alpha > 0 {
            DrawRectangle(
                0,
                56,
                width,
                height - 98,
                Color {
                    a: alpha.min(36),
                    ..accent
                },
            );
        }
    }

    fn draw_heading(
        requested: FxQuality,
        active: FxQuality,
        margin: i32,
        scale: i32,
        accent: Color,
    ) {
        text("TETRAD WELL", margin, 8 * scale, 17 * scale, INK);
        text(
            "GEODE SURVEY / 3D POLY-CUBES",
            margin,
            33 * scale,
            7 * scale,
            DIM,
        );
        text_right(
            active.label(),
            11 * scale,
            11 * scale,
            Color::hex(0x111f2a),
            accent,
        );
        if active != requested {
            text_right(
                &format!("REQUESTED {}", requested.label().trim_start_matches("FX ")),
                34 * scale,
                7 * scale,
                PANEL,
                DIM,
            );
        }
    }

    fn draw_stats(snapshot: &GameSnapshot, width: i32, scale: i32, camera_mode: CameraMode) {
        text(
            &format!("SCORE {:06}", snapshot.score),
            width / 2 - 100 * scale,
            9 * scale,
            10 * scale,
            INK,
        );
        text(
            &format!(
                "BEST {:06}  STAGE {:02}  GRAVITY {}  {} CAM",
                snapshot.best_score,
                snapshot.stage,
                gravity_label(snapshot.gravity),
                camera_mode.label()
            ),
            width / 2 - 95 * scale,
            30 * scale,
            7 * scale,
            DIM,
        );
    }

    fn draw_footer(
        snapshot: &GameSnapshot,
        height: i32,
        footer: i32,
        margin: i32,
        scale: i32,
        accent: Color,
        reduced_motion: bool,
    ) {
        let charge_x = margin;
        let charge_y = height - footer - 13 * scale;
        let charge_width = 88 * scale;
        DrawRectangle(
            charge_x,
            charge_y,
            charge_width,
            6 * scale,
            Color::hex(0x203441),
        );
        DrawRectangle(
            charge_x,
            charge_y,
            charge_width * snapshot.charge.min(4) as i32 / 4,
            6 * scale,
            accent,
        );
        text(
            &format!("SHOCKWAVE {}/4", snapshot.charge.min(4)),
            charge_x + charge_width + 9 * scale,
            charge_y - 4 * scale,
            7 * scale,
            INK,
        );
        text_right(
            &format!(
                "LAYERS {:03}  COMBO {:02}",
                snapshot.cleared_layers, snapshot.combo
            ),
            height - footer + 8 * scale,
            8 * scale,
            PANEL,
            DIM,
        );
        text(
            if reduced_motion {
                "D-PAD MOVE   A ROTATE   B HOLD   X GRAVITY   Y WAVE   L/R DROP   L3 CAMERA   R3 MOTION ON"
            } else {
                "D-PAD MOVE   A ROTATE   B HOLD   X GRAVITY   Y WAVE   L/R DROP   L3 CAMERA   R3 MOTION"
            },
            margin,
            height - 19 * scale,
            7 * scale,
            INK,
        );
    }

    fn draw_status(mode: GameMode, width: i32, height: i32, scale: i32, accent: Color) {
        if mode == GameMode::Playing {
            return;
        }
        let label = match mode {
            GameMode::Title => "PRESS A DIRECTION OR START",
            GameMode::Playing => "",
            GameMode::StageClear => "LAYER CASCADE",
            GameMode::Paused => "PAUSED / START TO RESUME",
            GameMode::GameOver => "WELL OVERFLOW / PRESS TO RESET",
        };
        let tint = if mode == GameMode::GameOver {
            Color::hex(0xff9a77)
        } else {
            accent
        };
        text_center(label, width / 2, height / 2, 11 * scale, tint);
    }

    fn draw_previews(snapshot: &GameSnapshot, width: i32, scale: i32, accent: Color) {
        draw_preview("HOLD", snapshot.held, 14 * scale, 94 * scale, scale, accent);
        draw_preview(
            "NEXT",
            snapshot.next,
            width - 92 * scale,
            94 * scale,
            scale,
            accent,
        );
    }

    fn draw_preview(title: &str, shard: Option<Shard>, x: i32, y: i32, scale: i32, accent: Color) {
        let panel_width = 78 * scale;
        let panel_height = 72 * scale;
        DrawRectangle(x, y, panel_width, panel_height, Color { a: 205, ..PANEL });
        DrawRectangleLines(x, y, panel_width, panel_height, Color { a: 190, ..accent });
        text(title, x + 7 * scale, y + 6 * scale, 7 * scale, DIM);
        let Some(shard) = shard else {
            text("--", x + 30 * scale, y + 35 * scale, 10 * scale, DIM);
            return;
        };
        let min_x = shard.cells.iter().map(|cell| cell.x).min().unwrap_or(0);
        let min_y = shard.cells.iter().map(|cell| cell.y).min().unwrap_or(0);
        let min_z = shard.cells.iter().map(|cell| cell.z).min().unwrap_or(0);
        let cell_size = 9 * scale;
        for cell in shard.cells {
            let depth = cell.z as i32 - min_z as i32;
            let cell_x =
                x + 15 * scale + (cell.x as i32 - min_x as i32) * cell_size + depth * 2 * scale;
            let cell_y =
                y + 31 * scale - (cell.y as i32 - min_y as i32) * cell_size - depth * 2 * scale;
            let tint = if depth == 0 {
                accent
            } else {
                Color::hex(0x9bb3bd)
            };
            DrawRectangle(cell_x, cell_y, cell_size - scale, cell_size - scale, tint);
        }
    }

    fn accent(stage: u16) -> Color {
        match stage % 4 {
            0 => Color::hex(0x59d8cb),
            1 => Color::hex(0xffb86b),
            2 => Color::hex(0x9b9bff),
            _ => Color::hex(0xf176b3),
        }
    }

    fn gravity_label(gravity: Gravity) -> &'static str {
        match gravity {
            Gravity::PositiveX => "+X",
            Gravity::PositiveZ => "+Z",
            Gravity::NegativeX => "-X",
            Gravity::NegativeZ => "-Z",
        }
    }

    fn text(value: &str, x: i32, y: i32, size: i32, color: Color) {
        let c_value = CString::new(value).expect("HUD text has no nul bytes");
        DrawText(&c_value, x + 1, y + 1, size, Color::BLACK);
        DrawText(&c_value, x, y, size, color);
    }

    fn text_right(value: &str, y: i32, size: i32, background: Color, color: Color) {
        let c_value = CString::new(value).expect("HUD text has no nul bytes");
        let width = MeasureText(&c_value, size);
        let padding = (size / 8).max(1) * 8;
        let x = screen_width() - 16 - width - padding;
        DrawRectangle(
            x - padding / 2,
            y - 2,
            width + padding,
            size + 4,
            background,
        );
        text(value, x, y, size, color);
    }

    fn text_center(value: &str, center_x: i32, center_y: i32, size: i32, color: Color) {
        let c_value = CString::new(value).expect("HUD text has no nul bytes");
        let width = MeasureText(&c_value, size);
        let x = center_x - width / 2;
        let y = center_y - size / 2;
        DrawRectangle(
            x - 12,
            y - 6,
            width + 24,
            size + 12,
            Color { a: 195, ..PANEL },
        );
        DrawRectangle(x - 12, y - 6, 3, size + 12, color);
        text(value, x, y, size, color);
    }
}

#[cfg(target_arch = "wasm32")]
pub use platform::draw;

#[cfg(not(target_arch = "wasm32"))]
pub fn draw(
    _snapshot: &GameSnapshot,
    _requested: FxQuality,
    _active: FxQuality,
    _reduced_motion: bool,
    _camera_mode: CameraMode,
    _flash_alpha: u8,
) {
}
