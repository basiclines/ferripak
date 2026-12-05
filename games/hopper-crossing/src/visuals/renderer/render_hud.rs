use std::ffi::CString;

use raylib::*;

use crate::gameplay::GameMode;

use super::{QualityTier, SceneFrame};

const INK: Color = Color::hex(0xf1f6fc);

pub(super) fn draw(frame: &SceneFrame, tier: QualityTier) {
    begin_virtual_2d();
    let mode = match frame.hud.mode {
        GameMode::Title => "READY TO CROSS",
        GameMode::Attract => "AUTOPILOT",
        GameMode::Playing => "CROSSING",
        GameMode::StageClear => "DOCK SECURED",
        GameMode::Paused => "PAUSED",
        GameMode::GameOver => "RUN COMPLETE",
    };
    let active_badge = match tier {
        QualityTier::Low => "FX LOW",
        QualityTier::Medium => "FX MEDIUM",
        QualityTier::High => "FX HIGH",
        QualityTier::Ultra => "FX ULTRA",
    };
    text("HOPPER CROSSING", 18, 12, 18);
    text(mode, 20, 39, 11);
    text(
        &format!(
            "SCORE {:06}   BEST DOCK {}",
            frame.hud.score,
            frame.hud.target_dock + 1
        ),
        18,
        324,
        12,
    );
    text(
        &format!(
            "LIVES {}   CHARGE {}   WAVE {}   {:02}s",
            frame.hud.lives, frame.hud.rewind_charges, frame.hud.wave, frame.hud.timer_seconds
        ),
        18,
        344,
        10,
    );
    let requested_badge = match frame.requested_tier {
        QualityTier::Low => "FX LOW",
        QualityTier::Medium => "FX MEDIUM",
        QualityTier::High => "FX HIGH",
        QualityTier::Ultra => "FX ULTRA",
    };
    let badge = if tier == frame.requested_tier {
        active_badge.to_owned()
    } else {
        format!("REQ {requested_badge} -> {active_badge}")
    };
    let badge_width = MeasureText(&CString::new(badge.as_str()).expect("badge has no NUL"), 10);
    text(&badge, SCREEN_WIDTH - 18 - badge_width, 15, 10);
    if frame.hud.warning != super::super::hud::HudWarning::None {
        text("HAZARD", 285, 14, 12);
    }
    end_virtual_2d();
}

fn text(value: &str, x: i32, y: i32, size: i32) {
    let text = CString::new(value).expect("HUD text has no NUL");
    DrawText(&text, x + 1, y + 1, size, Color::BLACK);
    DrawText(&text, x, y, size, INK);
}
