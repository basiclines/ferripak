use crate::{gameplay::GameSnapshot, visuals::QualityTier};

#[cfg(target_arch = "wasm32")]
use std::ffi::CString;

#[cfg(target_arch = "wasm32")]
use raylib::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudModel {
    pub stage: u8,
    pub wave: u8,
    pub score: u32,
    pub hearts: u8,
    pub dew_lights: u8,
    pub gate_charge: u8,
    pub quality_tier: QualityTier,
}

pub const fn from_snapshot(snapshot: &GameSnapshot, quality_tier: QualityTier) -> HudModel {
    HudModel {
        stage: snapshot.run.stage,
        wave: snapshot.run.wave,
        score: snapshot.run.score,
        hearts: snapshot.player.hearts,
        dew_lights: snapshot.objectives.dew_lights,
        gate_charge: snapshot.objectives.gate_charge,
        quality_tier,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn draw(snapshot: &GameSnapshot, requested: QualityTier, active: QualityTier) {
    let width = screen_width().max(1);
    let height = screen_height().max(1);
    let scale = (width as f32 / 640.0).min(height as f32 / 360.0).max(0.65);
    let model = from_snapshot(snapshot, active);
    let margin = (14.0 * scale) as i32;
    draw_header(
        width,
        margin,
        scale,
        &model,
        snapshot.run.best_score,
        requested,
    );
    draw_footer(width, height, margin, scale, snapshot, &model);
}

#[cfg(target_arch = "wasm32")]
fn draw_header(
    width: i32,
    margin: i32,
    scale: f32,
    model: &HudModel,
    best_score: u32,
    requested: QualityTier,
) {
    let panel = Color {
        a: 218,
        ..Color::hex(0x07141d)
    };
    let line = Color {
        a: 165,
        ..Color::hex(0x426474)
    };
    let text = Color::hex(0xe4f6ed);
    let muted = Color::hex(0x91b3ad);
    let top_height = (57.0 * scale) as i32;

    DrawRectangle(margin, margin, width - margin * 2, top_height, panel);
    DrawRectangle(
        margin,
        margin,
        (3.0 * scale) as i32,
        top_height,
        Color::hex(0x79f0c1),
    );
    DrawRectangleLines(margin, margin, width - margin * 2, top_height, line);
    label(
        "GLIMMER CIRCUIT",
        margin + (13.0 * scale) as i32,
        margin + (7.0 * scale) as i32,
        (14.0 * scale) as i32,
        text,
    );
    label(
        &format!("STAGE {:02}  /  WAVE {}", model.stage, model.wave),
        margin + (14.0 * scale) as i32,
        margin + (32.0 * scale) as i32,
        (8.0 * scale) as i32,
        muted,
    );

    let status = format!("SCORE {:06}   BEST {:06}", model.score, best_score);
    let status_width = measure(&status, (9.0 * scale) as i32);
    label(
        &status,
        width / 2 - status_width / 2,
        margin + (12.0 * scale) as i32,
        (9.0 * scale) as i32,
        text,
    );
    label(
        &format!(
            "DEW {:02}/12   GATE {}/3",
            12_u8.saturating_sub(model.dew_lights),
            model.gate_charge.min(3)
        ),
        width / 2 - (63.0 * scale) as i32,
        margin + (32.0 * scale) as i32,
        (8.0 * scale) as i32,
        Color::hex(0x9debd8),
    );

    let tier_name = if requested == model.quality_tier {
        format!("FX {}", model.quality_tier.label().to_ascii_uppercase())
    } else {
        format!(
            "FX {} > {}",
            requested.label().to_ascii_uppercase(),
            model.quality_tier.label().to_ascii_uppercase()
        )
    };
    let badge_width = measure(&tier_name, (8.0 * scale) as i32) + (16.0 * scale) as i32;
    let badge_x = width - margin - badge_width - (9.0 * scale) as i32;
    DrawRectangle(
        badge_x,
        margin + (9.0 * scale) as i32,
        badge_width,
        (23.0 * scale) as i32,
        Color::hex(0x19362f),
    );
    label(
        &tier_name,
        badge_x + (8.0 * scale) as i32,
        margin + (15.0 * scale) as i32,
        (8.0 * scale) as i32,
        Color::hex(0xa6ffdc),
    );
}

#[cfg(target_arch = "wasm32")]
fn draw_footer(
    width: i32,
    height: i32,
    margin: i32,
    scale: f32,
    snapshot: &GameSnapshot,
    model: &HudModel,
) {
    let panel = Color {
        a: 218,
        ..Color::hex(0x07141d)
    };
    let line = Color {
        a: 165,
        ..Color::hex(0x426474)
    };
    let muted = Color::hex(0x91b3ad);
    let bottom_height = (43.0 * scale) as i32;
    let y = height - margin - bottom_height;
    DrawRectangle(margin, y, width - margin * 2, bottom_height, panel);
    DrawRectangleLines(margin, y, width - margin * 2, bottom_height, line);
    let ribbon = snapshot.objectives.ribbon.map_or_else(
        || format!("RIBBON CHARGES {}", snapshot.objectives.ribbon_charges),
        |ribbon| format!("RIBBON {:02}s", ribbon.ticks_remaining.div_ceil(60)),
    );
    label(
        &format!(
            "LIVES {}   COMBO x{}   {}",
            model.hearts, snapshot.objectives.combo, ribbon
        ),
        margin + (10.0 * scale) as i32,
        y + (8.0 * scale) as i32,
        (8.0 * scale) as i32,
        Color::hex(0xf7c7bd),
    );
    let mode = mode_label(snapshot.run.mode);
    label(
        &format!("{mode}   D-PAD MOVE   B RIBBON   A GATE"),
        margin + (10.0 * scale) as i32,
        y + (25.0 * scale) as i32,
        (7.0 * scale) as i32,
        muted,
    );
}

#[cfg(target_arch = "wasm32")]
fn mode_label(mode: crate::gameplay::GameMode) -> &'static str {
    use crate::gameplay::GameMode;
    match mode {
        GameMode::Title => "READY",
        GameMode::Attract => "NIGHT GARDEN",
        GameMode::Playing => "LIVE",
        GameMode::StageClear => "STAGE CLEAR",
        GameMode::Paused => "PAUSED",
        GameMode::GameOver => "GARDEN AT REST",
    }
}

#[cfg(target_arch = "wasm32")]
fn label(value: &str, x: i32, y: i32, size: i32, color: Color) {
    let value = CString::new(value).expect("HUD labels must not contain NUL bytes");
    DrawText(&value, x + 1, y + 1, size, Color::BLACK);
    DrawText(&value, x, y, size, color);
}

#[cfg(target_arch = "wasm32")]
fn measure(value: &str, size: i32) -> i32 {
    MeasureText(
        &CString::new(value).expect("HUD labels must not contain NUL bytes"),
        size,
    )
}
