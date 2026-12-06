use crate::gameplay::{GameMode, GameSnapshot};
#[cfg(target_arch = "wasm32")]
use crate::visuals::postfx::QualityTier;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudState {
    pub title: &'static str,
    pub score: u32,
    pub wave: u16,
    pub lives: u8,
    pub combo: u16,
    pub burst_charge: u16,
    pub paused: bool,
}

pub fn state(snapshot: &GameSnapshot) -> HudState {
    let title = match snapshot.mode {
        GameMode::Attract => "METEOR DRIFT",
        GameMode::Playing => "SALVAGE RUN",
        GameMode::Paused => "PAUSED",
        GameMode::StageClear => "BELT CLEARED",
        GameMode::GameOver => "RUN ENDED",
    };
    HudState {
        title,
        score: snapshot.score,
        wave: snapshot.wave,
        lives: snapshot.lives,
        combo: snapshot.combo,
        burst_charge: snapshot.burst_charge,
        paused: snapshot.mode == GameMode::Paused,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn draw(snapshot: &GameSnapshot, tier: QualityTier, arena_radius: i32) {
    use raylib::*;

    let status = state(snapshot);
    begin_virtual_2d();
    draw_header(&status, tier);
    draw_stats(&status);
    draw_arena_radius(arena_radius);
    draw_controls();
    draw_mode_prompt(snapshot.mode);
    end_virtual_2d();
}

#[cfg(target_arch = "wasm32")]
fn draw_header(status: &HudState, tier: QualityTier) {
    use raylib::*;

    DrawRectangle(16, 13, 2, 35, Color::hex(0x43e4d3));
    label("METEOR DRIFT", 25, 12, 18, Color::hex(0xf2f7ff));
    label(status.title, 26, 34, 8, Color::hex(0x79a5bb));
    label_right(
        match tier {
            QualityTier::Low => "FX LOW",
            QualityTier::Medium => "FX MEDIUM",
            QualityTier::High => "FX HIGH",
            QualityTier::Ultra => "FX ULTRA",
        },
        15,
        9,
        Color::hex(0x64eddf),
    );
    label_right(
        &format!("SCORE {:06}", status.score),
        34,
        12,
        Color::hex(0xffffff),
    );
}

#[cfg(target_arch = "wasm32")]
fn draw_stats(status: &HudState) {
    use raylib::*;

    DrawRectangle(
        16,
        63,
        608,
        1,
        Color {
            a: 75,
            ..Color::hex(0x77b5cb)
        },
    );
    label(
        &format!("WAVE {:02}", status.wave),
        19,
        72,
        10,
        Color::hex(0xc9e7f2),
    );
    label(
        &format!("LIVES {:02}", status.lives),
        125,
        72,
        10,
        Color::hex(0xc9e7f2),
    );
    label(
        &format!("COMBO {}X", status.combo.max(1)),
        234,
        72,
        10,
        Color::hex(0xffcf72),
    );
    label("CORE CHARGE", 377, 72, 8, Color::hex(0x96b6c8));
    DrawRectangle(454, 74, 145, 7, Color::hex(0x183341));
    DrawRectangle(
        454,
        74,
        (145 * status.burst_charge.min(100) as i32 / 100).max(0),
        7,
        Color::hex(0x4fe9da),
    );
    DrawRectangleLines(
        453,
        73,
        147,
        9,
        Color {
            a: 155,
            ..Color::hex(0x58c9cd)
        },
    );
}

#[cfg(target_arch = "wasm32")]
fn draw_arena_radius(arena_radius: i32) {
    use raylib::*;

    let normalized = ((arena_radius as f32 / 65_536.0 - 12.0) / 6.0).clamp(0.0, 1.0);
    label("SAFE RADIUS", 20, 320, 8, Color::hex(0x8db3c1));
    DrawRectangle(95, 322, 106, 5, Color::hex(0x183341));
    DrawRectangle(
        95,
        322,
        (106.0 * normalized) as i32,
        5,
        Color::hex(0x48dfd1),
    );
}

#[cfg(target_arch = "wasm32")]
fn draw_controls() {
    use raylib::*;

    label(
        "D-PAD / STEER    A / PULSE    B / BRAKE    X / BURST    Y / CAMERA",
        20,
        340,
        7,
        Color::hex(0x8db3c1),
    );
    label_right("SELECT / FX", 340, 7, Color::hex(0x8db3c1));
}

#[cfg(target_arch = "wasm32")]
fn draw_mode_prompt(mode: GameMode) {
    use std::ffi::CString;

    use raylib::*;

    if matches!(
        mode,
        GameMode::Attract | GameMode::Paused | GameMode::StageClear | GameMode::GameOver
    ) {
        let prompt = match mode {
            GameMode::Attract => "PRESS A OR START TO LAUNCH",
            GameMode::Paused => "START TO RESUME",
            GameMode::StageClear => "BELT SECURED  /  A TO ADVANCE",
            GameMode::GameOver => "A OR START TO REDEPLOY",
            GameMode::Playing => "",
        };
        let text = CString::new(prompt).expect("static HUD prompt has no NUL");
        let width = MeasureText(&text, 13);
        DrawRectangle(
            161,
            159,
            318,
            42,
            Color {
                a: 205,
                ..Color::hex(0x081722)
            },
        );
        DrawRectangleLines(
            161,
            159,
            318,
            42,
            Color {
                a: 175,
                ..Color::hex(0x44cfca)
            },
        );
        label(
            prompt,
            (SCREEN_WIDTH - width) / 2,
            174,
            13,
            Color::hex(0xf2f7ff),
        );
    }
}

#[cfg(target_arch = "wasm32")]
fn label(text: &str, x: i32, y: i32, size: i32, color: raylib::Color) {
    let text = std::ffi::CString::new(text).expect("HUD text has no NUL");
    raylib::DrawText(&text, x + 1, y + 1, size, raylib::Color::BLACK);
    raylib::DrawText(&text, x, y, size, color);
}

#[cfg(target_arch = "wasm32")]
fn label_right(text: &str, y: i32, size: i32, color: raylib::Color) {
    let value = std::ffi::CString::new(text).expect("HUD text has no NUL");
    let x = raylib::SCREEN_WIDTH - 19 - raylib::MeasureText(&value, size);
    label(text, x, y, size, color);
}
