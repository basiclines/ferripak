//! 2D HUD, Hangar showroom UI, Race minimap and Victory podium overlay for Slipstream 3D.

use std::ffi::CString;

use raylib::*;
use slipstream_ecs::{
    RacePhase, RaceSnapshot, RacerView, SHIPS,
    track::{Track, Vec2},
};
use slipstream_play::{FrameView, ResultsView, format_time};

const BG_DARK: Color = Color { r: 8, g: 14, b: 24, a: 215 };
const PANEL: Color = Color { r: 17, g: 31, b: 46, a: 225 };
const PANEL_HI: Color = Color { r: 32, g: 56, b: 74, a: 240 };
const INK: Color = Color::hex(0xF2F5FA);
const DIM: Color = Color::hex(0x98ADBD);
const ACCENT: Color = Color::hex(0x47D5CE);
const GOOD: Color = Color::hex(0x3DDC97);
const WARN: Color = Color::hex(0xFFB347);
const GOLD: Color = Color::hex(0xFFE040);

pub fn draw_text(line: &str, x: i32, y: i32, size: i32, color: Color) {
    let Ok(cstr) = CString::new(line) else { return };
    DrawText(&cstr, x + 1, y + 1, size, Color { r: 0, g: 0, b: 0, a: color.a });
    DrawText(&cstr, x, y, size, color);
}

pub fn draw_text_centered(line: &str, cx: i32, y: i32, size: i32, color: Color) {
    let Ok(cstr) = CString::new(line) else { return };
    let w = MeasureText(&cstr, size);
    draw_text(line, cx - w / 2, y, size, color);
}

pub fn draw_text_right(line: &str, rx: i32, y: i32, size: i32, color: Color) {
    let Ok(cstr) = CString::new(line) else { return };
    let w = MeasureText(&cstr, size);
    draw_text(line, rx - w, y, size, color);
}

pub fn draw_hangar_ui(frame: &FrameView<'_>, fx_name: &str) {
    DrawRectangle(0, 0, SCREEN_WIDTH, 38, Color { r: 7, g: 12, b: 20, a: 230 });
    DrawRectangle(0, 37, SCREEN_WIDTH, 2, Color { r: 58, g: 186, b: 208, a: 200 });
    DrawRectangle(0, 0, 4, 38, ACCENT);
    draw_text("SLIPSTREAM", 14, 7, 20, INK);
    draw_text("AG RACING LEAGUE", 154, 13, 10, ACCENT);
    draw_text_right(fx_name, SCREEN_WIDTH - 14, 13, 10, GOLD);

    for (i, def) in SHIPS.iter().enumerate() {
        let y = 46 + i as i32 * 34;
        let sel = i == frame.pick;
        DrawRectangle(12, y, 168, 30, if sel { PANEL_HI } else { PANEL });
        DrawRectangle(12, y, 5, 30, Color::hex(def.color));
        if sel {
            DrawRectangleLines(12, y, 168, 30, ACCENT);
        }
        draw_text(&format!("{:02} {}", i + 1, def.name), 23, y + 4, 12, if sel { INK } else { DIM });
        draw_text(def.provider, 23, y + 17, 10, DIM);
    }

    let def = SHIPS[frame.pick];
    draw_text(&format!("{:02} // {}", frame.pick + 1, def.name), 196, 46, 20, INK);
    draw_text(def.provider, 196, 68, 10, DIM);
    if let Some(best) = frame.best_time {
        draw_text_right(&format!("BEST {}", format_time(best)), SCREEN_WIDTH - 14, 48, 10, GOLD);
    }

    DrawRectangle(192, 234, 436, 92, Color { r: 8, g: 16, b: 26, a: 222 });
    DrawRectangle(192, 234, 3, 92, Color::hex(def.color));
    DrawRectangleLines(192, 234, 436, 92, Color { r: 52, g: 92, b: 112, a: 180 });

    draw_stat_bar(202, 244, "ACCEL", def.acceleration, GOOD);
    draw_stat_bar(202, 266, "DEF", def.defense, ACCENT);
    draw_stat_bar(202, 288, "WEIGHT", def.weight, WARN);

    let sx = 418;
    draw_text(&format!("SPEED: {} KM/H", frame.settings.speed), sx, 244, 10, GOLD);
    draw_text(&format!("LAPS:  {}", frame.settings.laps), sx, 260, 10, INK);
    draw_text(
        &format!("GRID:  {}", if frame.ai_count == 0 { "SOLO" } else { "8 SHIPS" }),
        sx,
        276,
        10,
        INK,
    );
    draw_text(frame.biome.name(), sx, 294, 10, ACCENT);

    draw_track_thumb(frame.preview_track, SCREEN_WIDTH - 96, 64, 82, 66);

    DrawRectangle(0, 334, SCREEN_WIDTH, 26, Color { r: 8, g: 15, b: 26, a: 235 });
    draw_text(
        "L/R: SHIP  U/D: SPEED  L1/R1: BIOME  X: LAPS  Y: GRID  SEL: FX",
        10,
        342,
        10,
        DIM,
    );
    draw_text_right("A: RACE", SCREEN_WIDTH - 12, 340, 12, GOOD);
}

fn draw_stat_bar(x: i32, y: i32, label: &str, value: u8, color: Color) {
    draw_text(label, x, y + 1, 10, DIM);
    for i in 0..5i32 {
        let on = i < value as i32;
        DrawRectangle(
            x + 56 + i * 26,
            y,
            22,
            10,
            if on { color } else { Color { r: 26, g: 40, b: 56, a: 255 } },
        );
    }
}

fn draw_track_thumb(track: &Track, x: i32, y: i32, w: i32, h: i32) {
    DrawRectangle(x, y, w, h, Color { r: 8, g: 14, b: 24, a: 195 });
    DrawRectangleLines(x, y, w, h, Color { r: 72, g: 112, b: 132, a: 180 });
    let (minx, miny, maxx, maxy) = track.bounds();
    let sw = (maxx - minx).max(1.0);
    let sh = (maxy - miny).max(1.0);
    let scale = ((w as f32 - 14.0) / sw).min((h as f32 - 14.0) / sh);
    let cx = (minx + maxx) * 0.5;
    let cy = (miny + maxy) * 0.5;
    let map = |p: Vec2| {
        vec2(
            x as f32 + w as f32 * 0.5 + (p.x - cx) * scale,
            y as f32 + h as f32 * 0.5 + (p.y - cy) * scale,
        )
    };
    for (pts, closed) in track.paths() {
        let segs = pts.len().saturating_sub(usize::from(!closed));
        for i in 0..segs {
            DrawLineEx(map(pts[i]), map(pts[(i + 1) % pts.len()]), 1.6, ACCENT);
        }
    }
}

pub fn draw_race_hud(
    track: &Track,
    snap: &RaceSnapshot,
    paused: bool,
    hit_flash: f32,
    fx_name: &str,
    player_name: &str,
) {
    let local = snap.racers.iter().find(|r| r.is_local);

    if hit_flash > 0.01 {
        let a = (hit_flash.clamp(0.0, 1.0) * 145.0) as u8;
        let col = Color { r: 255, g: 98, b: 56, a };
        DrawRectangle(0, 48, 8, SCREEN_HEIGHT - 96, col);
        DrawRectangle(SCREEN_WIDTH - 8, 48, 8, SCREEN_HEIGHT - 96, col);
    }

    DrawRectangle(SCREEN_WIDTH / 2 - 54, 8, 108, 24, BG_DARK);
    draw_text_centered(&format_time(snap.elapsed), SCREEN_WIDTH / 2, 12, 16, INK);

    if snap.phase == RacePhase::Countdown {
        let num = snap.countdown.ceil().max(1.0) as u32;
        draw_text_centered(&format!("{num}"), SCREEN_WIDTH / 2, 92, 50, GOLD);
        draw_text_centered("GET READY", SCREEN_WIDTH / 2, 146, 14, INK);
    } else if !snap.message.is_empty() {
        draw_text_centered(&snap.message, SCREEN_WIDTH / 2, 36, 14, GOLD);
    }

    if let Some(me) = local {
        if me.boost > 0.0 {
            let a = (slipstream_ecs::boost_strength(me.boost) * 255.0) as u8;
            draw_text_centered("BOOST", SCREEN_WIDTH / 2, 54, 18, Color { r: 143, g: 244, b: 255, a });
        }
        if me.respawn > 0.0 {
            draw_text_centered(
                &format!("RECOVERING {:.1}", me.respawn),
                SCREEN_WIDTH / 2,
                160,
                18,
                Color::hex(0xFF7B54),
            );
        }

        let total_laps = snap.settings.laps.max(1);
        let lap = (me.lap + 1).min(total_laps);
        let place = snap
            .standings
            .iter()
            .position(|&i| snap.racers[i].id == me.id)
            .map_or(snap.racers.len(), |i| i + 1);
        DrawRectangle(10, 8, 108, 44, BG_DARK);
        DrawRectangle(10, 8, 3, 44, ACCENT);
        draw_text(&format!("LAP {lap}/{total_laps}"), 18, 12, 14, INK);
        draw_text(&format!("POS {place}/{}", snap.racers.len()), 18, 30, 14, GOLD);

        DrawRectangle(10, SCREEN_HEIGHT - 64, 148, 56, BG_DARK);
        DrawRectangle(10, SCREEN_HEIGHT - 64, 3, 56, if me.boost > 0.0 { GOLD } else { ACCENT });
        let kmh = me.kmh();
        draw_text(&format!("{kmh:4}"), 16, SCREEN_HEIGHT - 60, 24, INK);
        draw_text("KM/H", 86, SCREEN_HEIGHT - 48, 10, DIM);
        // Segmented motorsport thrust speedometer bar (shifts cyan -> gold -> boost magenta)
        let frac = (kmh as f32 / (snap.settings.speed as f32 * 1.15).max(1.0)).clamp(0.0, 1.0);
        let lit_segs = (frac * 14.0).round() as i32;
        for s in 0..14i32 {
            let col = if s < lit_segs {
                if me.boost > 0.0 && s >= 10 {
                    Color { r: 245, g: 82, b: 185, a: 255 }
                } else if s >= 10 {
                    GOLD
                } else {
                    ACCENT
                }
            } else {
                Color { r: 28, g: 38, b: 50, a: 255 }
            };
            DrawRectangle(18 + s * 9, SCREEN_HEIGHT - 33, 7, 6, col);
        }
        let hull = me.hull.clamp(0.0, 100.0);
        draw_text("HULL", 18, SCREEN_HEIGHT - 22, 10, DIM);
        DrawRectangle(52, SCREEN_HEIGHT - 21, 96, 8, Color { r: 34, g: 40, b: 52, a: 255 });
        let h_col = if hull > 60.0 {
            Color::hex(0x58D86C)
        } else if hull > 30.0 {
            Color::hex(0xF2B72C)
        } else {
            Color::hex(0xF05048)
        };
        DrawRectangle(52, SCREEN_HEIGHT - 21, (hull * 0.96).ceil() as i32, 8, h_col);

        DrawRectangle(SCREEN_WIDTH - 122, SCREEN_HEIGHT - 44, 112, 36, BG_DARK);
        DrawRectangle(SCREEN_WIDTH - 13, SCREEN_HEIGHT - 44, 3, 36, match me.weapon {
            Some(w) => Color::hex(w.color()),
            None => DIM,
        });
        draw_text("WEAPON", SCREEN_WIDTH - 114, SCREEN_HEIGHT - 40, 10, DIM);
        match me.weapon {
            Some(w) => draw_text(w.name(), SCREEN_WIDTH - 114, SCREEN_HEIGHT - 26, 14, Color::hex(w.color())),
            None => draw_text("EMPTY", SCREEN_WIDTH - 114, SCREEN_HEIGHT - 26, 14, DIM),
        }
        draw_text_right(fx_name, SCREEN_WIDTH - 12, SCREEN_HEIGHT - 56, 10, ACCENT);
    }

    draw_minimap(track, snap, local, player_name);

    if paused {
        DrawRectangle(0, 0, SCREEN_WIDTH, SCREEN_HEIGHT, Color { r: 4, g: 8, b: 16, a: 175 });
        DrawRectangle(SCREEN_WIDTH / 2 - 110, 120, 220, 110, PANEL);
        DrawRectangleLines(SCREEN_WIDTH / 2 - 110, 120, 220, 110, ACCENT);
        draw_text_centered("PAUSED", SCREEN_WIDTH / 2, 134, 20, INK);
        draw_text_centered("A / START : RESUME", SCREEN_WIDTH / 2, 166, 10, GOOD);
        draw_text_centered("B : RESTART RACE", SCREEN_WIDTH / 2, 184, 10, GOLD);
        draw_text_centered("L / Y : HANGAR", SCREEN_WIDTH / 2, 202, 10, DIM);
    }
}

fn draw_minimap(track: &Track, snap: &RaceSnapshot, local: Option<&RacerView>, player_name: &str) {
    let (mx, my, mw, mh) = (SCREEN_WIDTH - 112, 8, 104, 88);
    DrawRectangle(mx, my, mw, mh, Color { r: 8, g: 14, b: 24, a: 215 });
    DrawRectangleLines(mx, my, mw, mh, Color { r: 90, g: 119, b: 143, a: 185 });
    draw_text("CIRCUIT", mx + 5, my + 4, 10, Color::hex(0xC8D7E4));
    let badge = if player_name.len() > 6 { &player_name[..6] } else { player_name };
    draw_text_right(badge, mx + mw - 5, my + 4, 10, GOLD);

    let (minx, miny, maxx, maxy) = track.bounds();
    let sw = (maxx - minx).max(1.0);
    let sh = (maxy - miny).max(1.0);
    let scale = ((mw as f32 - 18.0) / sw).min((mh as f32 - 26.0) / sh);
    let cx = (minx + maxx) * 0.5;
    let cy = (miny + maxy) * 0.5;
    let map = |p: Vec2| {
        vec2(
            mx as f32 + mw as f32 * 0.5 + (p.x - cx) * scale,
            my as f32 + 16.0 + (mh as f32 - 22.0) * 0.5 + (p.y - cy) * scale,
        )
    };

    for (pts, closed) in track.paths() {
        let n = pts.len();
        let segs = n.saturating_sub(usize::from(!closed));
        let step = if segs > 40 { 3 } else { 2 };
        let mut i = 0;
        while i < segs {
            let next = if closed { (i + step) % n } else { (i + step).min(n - 1) };
            DrawLineEx(map(pts[i]), map(pts[next]), 1.8, Color { r: 148, g: 196, b: 212, a: 255 });
            i += step;
        }
    }

    let (start, dir) = track.gate(0);
    let sp = map(start);
    let norm = vec2(-dir.y * 4.0, dir.x * 4.0);
    DrawLineEx(
        vec2(sp.x - norm.x, sp.y - norm.y),
        vec2(sp.x + norm.x, sp.y + norm.y),
        1.6,
        Color::WHITE,
    );

    for r in snap.racers.iter().filter(|r| !r.is_local) {
        let p = map(r.position);
        let col = if r.dnf || r.respawn > 0.0 {
            Color { r: 116, g: 128, b: 142, a: 255 }
        } else {
            Color::hex(SHIPS[r.ship].color)
        };
        DrawCircleV(p, 2.8, BG_DARK);
        DrawCircleV(p, 2.0, col);
    }

    if let Some(me) = local {
        let p = map(me.position);
        let fwd = Vec2::from_angle(me.angle);
        let right = Vec2::new(-fwd.y, fwd.x);
        let v = |along: f32, across: f32| {
            vec2(
                p.x + fwd.x * along + right.x * across,
                p.y + fwd.y * along + right.y * across,
            )
        };
        DrawCircleV(p, 4.5, BG_DARK);
        DrawTriangle(v(5.0, 0.0), v(-3.5, -3.5), v(-3.5, 3.5), GOLD);
    }
}

pub fn draw_results_ui(res: &ResultsView, player_name: &str) {
    let t = res.celebration_secs;
    let palette = [GOLD, ACCENT, GOOD, Color::hex(0xFF6B6B), Color::hex(0xA78BFA)];
    for i in 0..42u32 {
        let seed = i.wrapping_mul(2_654_435_761);
        let x = ((seed >> 8) % SCREEN_WIDTH as u32) as f32 + (t * 2.2 + i as f32).sin() * 14.0;
        let speed = 28.0 + ((seed >> 16) % 44) as f32;
        let y = (((seed >> 24) % SCREEN_HEIGHT as u32) as f32 + t * speed) % SCREEN_HEIGHT as f32;
        let col = palette[(i as usize) % palette.len()];
        DrawRectangle(x as i32, y as i32, 5, 3, col);
    }

    DrawRectangle(0, 0, SCREEN_WIDTH, 42, Color { r: 8, g: 14, b: 24, a: 220 });
    let title = if res.local_won { "VICTORY!" } else { "RACE FINISHED" };
    draw_text(title, 16, 10, 22, if res.local_won { GOLD } else { ACCENT });
    let winner_name = SHIPS[res.winner_ship].name;
    draw_text(&format!("WINNER: {winner_name}"), 212, 16, 12, INK);
    if res.new_record {
        draw_text_right("NEW RECORD!", SCREEN_WIDTH - 16, 14, 14, GOOD);
    }

    DrawRectangle(372, 52, 256, 266, Color { r: 10, g: 18, b: 30, a: 225 });
    DrawRectangleLines(372, 52, 256, 266, Color { r: 64, g: 108, b: 128, a: 185 });
    draw_text("STANDINGS", 384, 62, 14, ACCENT);
    for (idx, row) in res.standings.iter().take(8).enumerate() {
        let y = 84 + idx as i32 * 26;
        if row.is_local {
            DrawRectangle(378, y - 2, 244, 22, PANEL_HI);
        }
        DrawRectangle(382, y, 4, 18, Color::hex(SHIPS[row.ship].color));
        let label = if row.is_local {
            format!("{}. {} ({player_name})", idx + 1, SHIPS[row.ship].name)
        } else {
            format!("{}. {}", idx + 1, SHIPS[row.ship].name)
        };
        draw_text(&label, 392, y + 3, 12, if row.is_local { GOLD } else { INK });
        let time_str = match (row.finish_time, row.dnf) {
            (Some(ft), _) => format_time(ft),
            (None, true) => "DNF".into(),
            (None, false) => "--".into(),
        };
        draw_text_right(&time_str, 616, y + 3, 12, DIM);
    }

    if let Some(best) = res.best_time {
        draw_text(&format!("CLASS BEST: {}", format_time(best)), 18, 306, 12, GOLD);
    }

    DrawRectangle(0, 334, SCREEN_WIDTH, 26, Color { r: 8, g: 15, b: 26, a: 235 });
    draw_text("A / START: NEXT CIRCUIT   B: HANGAR", 16, 342, 10, INK);
}
