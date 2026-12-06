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
use std::ffi::CStr;
#[cfg(target_arch = "wasm32")]
use std::fmt;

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
    label(c"METEOR DRIFT", 25, 12, 18, Color::hex(0xf2f7ff));
    label(title_text(status.title), 26, 34, 8, Color::hex(0x79a5bb));
    label_right(
        match tier {
            QualityTier::Low => c"FX LOW",
            QualityTier::Medium => c"FX MEDIUM",
            QualityTier::High => c"FX HIGH",
            QualityTier::Ultra => c"FX ULTRA",
        },
        15,
        9,
        Color::hex(0x64eddf),
    );
    let score = formatted::<24>(format_args!("SCORE {:06}", status.score));
    label_right(score.as_c_str(), 34, 12, Color::hex(0xffffff));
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
    let wave = formatted::<16>(format_args!("WAVE {:02}", status.wave));
    label(wave.as_c_str(), 19, 72, 10, Color::hex(0xc9e7f2));
    let lives = formatted::<16>(format_args!("LIVES {:02}", status.lives));
    label(lives.as_c_str(), 125, 72, 10, Color::hex(0xc9e7f2));
    let combo = formatted::<16>(format_args!("COMBO {}X", status.combo.max(1)));
    label(combo.as_c_str(), 234, 72, 10, Color::hex(0xffcf72));
    label(c"CORE CHARGE", 377, 72, 8, Color::hex(0x96b6c8));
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
    label(c"SAFE RADIUS", 20, 320, 8, Color::hex(0x8db3c1));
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
        c"D-PAD / STEER    A / PULSE    B / BRAKE    X / BURST    Y / CAMERA",
        20,
        340,
        7,
        Color::hex(0x8db3c1),
    );
    label_right(c"SELECT / FX", 340, 7, Color::hex(0x8db3c1));
}

#[cfg(target_arch = "wasm32")]
fn draw_mode_prompt(mode: GameMode) {
    use raylib::*;

    let prompt = match mode {
        GameMode::Attract => Some(c"PRESS A OR START TO LAUNCH"),
        GameMode::Paused => Some(c"START TO RESUME"),
        GameMode::StageClear => Some(c"BELT SECURED  /  A TO ADVANCE"),
        GameMode::GameOver => Some(c"A OR START TO REDEPLOY"),
        GameMode::Playing => None,
    };
    if let Some(prompt) = prompt {
        let width = MeasureText(prompt, 13);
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
fn label(text: &CStr, x: i32, y: i32, size: i32, color: raylib::Color) {
    raylib::DrawText(text, x + 1, y + 1, size, raylib::Color::BLACK);
    raylib::DrawText(text, x, y, size, color);
}

#[cfg(target_arch = "wasm32")]
fn label_right(text: &CStr, y: i32, size: i32, color: raylib::Color) {
    let x = raylib::SCREEN_WIDTH - 19 - raylib::MeasureText(text, size);
    label(text, x, y, size, color);
}

#[cfg(target_arch = "wasm32")]
fn title_text(title: &str) -> &'static CStr {
    match title {
        "METEOR DRIFT" => c"METEOR DRIFT",
        "SALVAGE RUN" => c"SALVAGE RUN",
        "PAUSED" => c"PAUSED",
        "BELT CLEARED" => c"BELT CLEARED",
        "RUN ENDED" => c"RUN ENDED",
        _ => unreachable!("HUD title comes from the game mode"),
    }
}

#[cfg(target_arch = "wasm32")]
struct StackText<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

#[cfg(target_arch = "wasm32")]
impl<const N: usize> StackText<N> {
    fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    fn as_c_str(&self) -> &CStr {
        CStr::from_bytes_with_nul(&self.bytes[..=self.len])
            .expect("formatted HUD text is NUL-terminated")
    }
}

#[cfg(target_arch = "wasm32")]
impl<const N: usize> fmt::Write for StackText<N> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        if value.as_bytes().contains(&0) {
            return Err(fmt::Error);
        }
        let end = self.len.checked_add(value.len()).ok_or(fmt::Error)?;
        if end >= N {
            return Err(fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(value.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
fn formatted<const N: usize>(args: fmt::Arguments<'_>) -> StackText<N> {
    let mut text = StackText::new();
    fmt::write(&mut text, args).expect("HUD text buffer capacity exceeded");
    text
}
