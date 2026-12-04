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
pub fn draw_failure(requested: QualityTier) {
    platform::draw_failure(requested);
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use std::{
        ffi::CStr,
        fmt::{self, Write},
    };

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
            text(c"EFFECTS FALLBACK ACTIVE", 460, 58, 7, Color::hex(0xffd17a));
        } else if frame % 240 < 120 {
            text(c"SOLAR / VOID", 542, 76, 7, Color::hex(0x9bb4cc));
        }
        end_virtual_2d();
    }

    pub fn draw_failure(requested: QualityTier) {
        begin_virtual_2d();
        DrawRectangle(0, 0, 640, 360, Color::hex(0x07111d));
        text_center(c"RENDER FAILURE", 320, 157, 17, Color::hex(0xff7c5e));
        text_center_fmt(
            format_args!("REQUESTED {}", requested.label()),
            320,
            190,
            9,
            Color::hex(0xe4f0ff),
        );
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
        text(c"STARFALL / BASTION DEFENSE", 18, 12, 14, ink);
        text_fmt(
            format_args!("STAGE {:02}   WAVE {:02}", hud.stage, hud.wave),
            20,
            34,
            8,
            Color::hex(0x9bb4cc),
        );
        text_right_fmt(format_args!("SCORE {:06}", hud.score), 13, 11, ink);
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
        text_center_fmt(format_args!("{}", active.label()), 552, 42, 8, badge_color);
    }

    fn draw_status(hud: &HudSnapshot, accent: Color) {
        let muted = Color::hex(0x9bb4cc);
        text(c"LIVES", 20, 74, 8, muted);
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
                Polarity::Solar => c"SOLAR",
                Polarity::Void => c"VOID",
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
        text(c"MEGA-BEAM", 174, 90, 7, muted);
        let integrity = hud.shield_integrity as i32 * 100 / 70;
        text(c"BASTION", 20, 107, 8, muted);
        DrawRectangle(80, 108, 88, 6, Color::hex(0x192a3b));
        DrawRectangle(80, 108, integrity * 88 / 100, 6, Color::hex(0x75c9d4));
        text_fmt(format_args!("{integrity:02}%"), 174, 106, 7, muted);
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
            c"D-PAD MOVE   A FIRE   B PHASE   Y BEAM   START PAUSE",
            18,
            340,
            8,
            Color::hex(0xe4f0ff),
        );
        text_right(c"SELECT / FX", 340, 8, Color::hex(0x9bb4cc));
    }

    fn draw_overlay(hud: &HudSnapshot, accent: Color) {
        let overlay = match hud.state {
            GameState::Title => Some((
                c"LAST LIGHT / DEFEND THE BASTION",
                c"PRESS A OR START TO SCRAMBLE",
            )),
            GameState::Paused => Some((c"PAUSED", c"START TO RESUME")),
            GameState::GameOver => Some((c"INTERCEPTOR LOST", c"PRESS A OR START TO REDEPLOY")),
            GameState::StageClear => Some((c"WAVE SECURED", c"A OR START / CONTINUE")),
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

    fn text(value: &CStr, x: i32, y: i32, size: i32, color: Color) {
        DrawText(value, x + 1, y + 1, size, Color::BLACK);
        DrawText(value, x, y, size, color);
    }

    fn text_right(value: &CStr, y: i32, size: i32, color: Color) {
        text(value, 622 - MeasureText(value, size), y, size, color);
    }

    fn text_center(value: &CStr, center_x: i32, y: i32, size: i32, color: Color) {
        text(
            value,
            center_x - MeasureText(value, size) / 2,
            y,
            size,
            color,
        );
    }

    fn text_fmt(args: fmt::Arguments<'_>, x: i32, y: i32, size: i32, color: Color) {
        let mut value = stack_text(args);
        text(value.as_cstr(), x, y, size, color);
    }

    fn text_right_fmt(args: fmt::Arguments<'_>, y: i32, size: i32, color: Color) {
        let mut value = stack_text(args);
        text_right(value.as_cstr(), y, size, color);
    }

    fn text_center_fmt(args: fmt::Arguments<'_>, x: i32, y: i32, size: i32, color: Color) {
        let mut value = stack_text(args);
        text_center(value.as_cstr(), x, y, size, color);
    }

    fn stack_text(args: fmt::Arguments<'_>) -> StackText<40> {
        let mut value = StackText::default();
        value
            .write_fmt(args)
            .expect("HUD formatted text exceeds its fixed buffer");
        value
    }

    struct StackText<const N: usize> {
        bytes: [u8; N],
        len: usize,
    }

    impl<const N: usize> Default for StackText<N> {
        fn default() -> Self {
            Self {
                bytes: [0; N],
                len: 0,
            }
        }
    }

    impl<const N: usize> StackText<N> {
        fn as_cstr(&mut self) -> &CStr {
            self.bytes[self.len] = 0;
            CStr::from_bytes_with_nul(&self.bytes[..=self.len])
                .expect("formatted HUD text has one NUL terminator")
        }
    }

    impl<const N: usize> Write for StackText<N> {
        fn write_str(&mut self, value: &str) -> fmt::Result {
            let end = self.len + value.len();
            if end >= N {
                return Err(fmt::Error);
            }
            self.bytes[self.len..end].copy_from_slice(value.as_bytes());
            self.len = end;
            Ok(())
        }
    }
}
