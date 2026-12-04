use crate::gameplay::{GameSnapshot, GameState, Polarity};

#[cfg(target_arch = "wasm32")]
use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudSnapshot {
    pub state: GameState,
    pub score: u32,
    pub lives: u8,
    pub stage: u8,
    pub wave: u8,
    pub polarity: Polarity,
    pub beam_charge: u8,
    pub shield_integrity: u32,
}

pub fn snapshot(game: &GameSnapshot) -> HudSnapshot {
    HudSnapshot {
        state: game.state,
        score: game.progression.score,
        lives: game.progression.lives,
        stage: game.progression.stage,
        wave: game.progression.wave,
        polarity: game.player.polarity,
        beam_charge: game.player.beam_charge,
        shield_integrity: game.shield_integrity(),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn draw(game: &GameSnapshot, requested: QualityTier, active: QualityTier, frame: u32) {
    platform::draw(game, requested, active, frame);
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use std::ffi::CString;

    use raylib::*;

    use super::{GameState, HudSnapshot, Polarity, QualityTier, snapshot};

    pub fn draw(
        game: &crate::gameplay::GameSnapshot,
        requested: QualityTier,
        active: QualityTier,
        frame: u32,
    ) {
        let hud = snapshot(game);
        let accent = polarity_tint(hud.polarity);
        begin_virtual_2d();
        draw_header(&hud, requested, active, accent);
        draw_status(&hud, accent);
        draw_footer(accent);
        draw_overlay(&hud, accent);
        if requested != active {
            text("EFFECTS FALLBACK ACTIVE", 460, 58, 7, Color::hex(0xffd17a));
        } else if frame % 240 < 120 {
            text("SOLAR / VOID", 542, 76, 7, Color::hex(0x9bb4cc));
        }
        end_virtual_2d();
    }

    fn draw_header(hud: &HudSnapshot, requested: QualityTier, active: QualityTier, accent: Color) {
        let ink = Color::hex(0xe4f0ff);
        DrawRectangle(
            0,
            0,
            640,
            56,
            Color {
                a: 205,
                ..Color::hex(0x08111d)
            },
        );
        DrawRectangle(0, 55, 640, 1, Color { a: 150, ..accent });
        text("STARFALL / BASTION DEFENSE", 18, 12, 14, ink);
        text(
            &format!("STAGE {:02}   WAVE {:02}", hud.stage, hud.wave),
            20,
            34,
            8,
            Color::hex(0x9bb4cc),
        );
        text_right(&format!("SCORE {:06}", hud.score), 13, 11, ink);
        let badge_color = if requested != active {
            Color::hex(0xffd17a)
        } else {
            Color::hex(0x9be8ff)
        };
        DrawRectangle(
            484,
            34,
            137,
            16,
            Color {
                a: 210,
                ..Color::hex(0x1b2c3d)
            },
        );
        text_center(active.label(), 552, 42, 8, badge_color);
    }

    fn draw_status(hud: &HudSnapshot, accent: Color) {
        let muted = Color::hex(0x9bb4cc);
        text("LIVES", 20, 74, 8, muted);
        for life in 0..3 {
            let tint = if life < hud.lives {
                accent
            } else {
                Color::hex(0x374555)
            };
            DrawRectangle(67 + life as i32 * 17, 74, 11, 9, tint);
        }
        text(
            match hud.polarity {
                Polarity::Solar => "SOLAR",
                Polarity::Void => "VOID",
            },
            20,
            91,
            8,
            accent,
        );
        DrawRectangle(80, 91, 88, 7, Color::hex(0x192a3b));
        DrawRectangle(
            80,
            91,
            hud.beam_charge as i32 * 88 / 100,
            7,
            Color::hex(0xffc15e),
        );
        text("MEGA-BEAM", 174, 90, 7, muted);
        let integrity = hud.shield_integrity as i32 * 100 / 70;
        text("BASTION", 20, 107, 8, muted);
        DrawRectangle(80, 108, 88, 6, Color::hex(0x192a3b));
        DrawRectangle(80, 108, integrity * 88 / 100, 6, Color::hex(0x75c9d4));
        text(&format!("{integrity:02}%"), 174, 106, 7, muted);
    }

    fn draw_footer(accent: Color) {
        DrawRectangle(
            0,
            330,
            640,
            30,
            Color {
                a: 185,
                ..Color::hex(0x08111d)
            },
        );
        DrawRectangle(0, 329, 640, 1, Color { a: 110, ..accent });
        text(
            "D-PAD MOVE   A FIRE   B PHASE   Y BEAM   START PAUSE",
            18,
            340,
            8,
            Color::hex(0xe4f0ff),
        );
        text_right("SELECT / FX", 340, 8, Color::hex(0x9bb4cc));
    }

    fn draw_overlay(hud: &HudSnapshot, accent: Color) {
        let overlay = match hud.state {
            GameState::Title => Some((
                "LAST LIGHT / DEFEND THE BASTION",
                "PRESS A OR START TO SCRAMBLE",
            )),
            GameState::Paused => Some(("PAUSED", "START TO RESUME")),
            GameState::GameOver => Some(("INTERCEPTOR LOST", "PRESS A OR START TO REDEPLOY")),
            GameState::StageClear => Some(("WAVE SECURED", "A OR START / CONTINUE")),
            GameState::Playing => None,
        };
        let Some((headline, prompt)) = overlay else {
            return;
        };
        DrawRectangle(
            126,
            145,
            388,
            78,
            Color {
                a: 220,
                ..Color::hex(0x07111d)
            },
        );
        DrawRectangleLines(126, 145, 388, 78, Color { a: 185, ..accent });
        text_center(headline, 320, 168, 15, Color::hex(0xe4f0ff));
        text_center(prompt, 320, 198, 8, accent);
    }

    fn polarity_tint(polarity: Polarity) -> Color {
        match polarity {
            Polarity::Solar => Color::hex(0xffbf67),
            Polarity::Void => Color::hex(0x63d9ff),
        }
    }

    fn text(value: &str, x: i32, y: i32, size: i32, color: Color) {
        let c = CString::new(value).expect("HUD text has no NUL bytes");
        DrawText(&c, x + 1, y + 1, size, Color::BLACK);
        DrawText(&c, x, y, size, color);
    }

    fn text_right(value: &str, y: i32, size: i32, color: Color) {
        let c = CString::new(value).expect("HUD text has no NUL bytes");
        text(value, 622 - MeasureText(&c, size), y, size, color);
    }

    fn text_center(value: &str, center_x: i32, y: i32, size: i32, color: Color) {
        let c = CString::new(value).expect("HUD text has no NUL bytes");
        text(value, center_x - MeasureText(&c, size) / 2, y, size, color);
    }
}
