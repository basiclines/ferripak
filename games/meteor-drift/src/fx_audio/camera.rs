use crate::gameplay::{GameMode, GameSnapshot};

const Q16_ONE: f32 = 65_536.0;
const MAX_LOOK_AHEAD: f32 = 1.5;
const MAX_BANK_RADIANS: f32 = 0.08;
const MAX_SHAKE_WORLD_UNITS: f32 = 0.16;
const IMPACT_SHAKE_TICKS: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    ArcadeOverhead,
    DynamicChase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraSettings {
    selected_mode: CameraMode,
    reduced_motion: bool,
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            selected_mode: CameraMode::ArcadeOverhead,
            reduced_motion: false,
        }
    }
}

impl CameraSettings {
    pub fn selected_mode(self) -> CameraMode {
        self.selected_mode
    }

    pub fn reduced_motion(self) -> bool {
        self.reduced_motion
    }

    pub fn toggle_mode(&mut self) {
        self.selected_mode = match self.selected_mode {
            CameraMode::ArcadeOverhead => CameraMode::DynamicChase,
            CameraMode::DynamicChase => CameraMode::ArcadeOverhead,
        };
    }

    pub fn toggle_reduced_motion(&mut self) {
        self.reduced_motion = !self.reduced_motion;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPlan {
    pub target: (i32, i32),
    pub perspective: bool,
    pub look_ahead: (i32, i32),
    pub bank: f32,
    pub shake: (f32, f32),
    pub stage_sweep: f32,
}

pub fn effective_mode(
    selected: CameraMode,
    core_override: Option<ferripak::CameraMode>,
) -> CameraMode {
    match core_override {
        Some(ferripak::CameraMode::Chase) => CameraMode::DynamicChase,
        Some(ferripak::CameraMode::Wide) => CameraMode::ArcadeOverhead,
        None => selected,
    }
}

pub fn plan(
    mode: CameraMode,
    snapshot: &GameSnapshot,
    reduced_motion: bool,
    impact_age: Option<u8>,
    impact_seed: u64,
) -> CameraPlan {
    let active_chase = mode == CameraMode::DynamicChase && snapshot.mode == GameMode::Playing;
    let look_ahead = if active_chase {
        velocity_look_ahead(snapshot)
    } else {
        (0, 0)
    };
    let bank = if active_chase && !reduced_motion {
        velocity_bank(snapshot)
    } else {
        0.0
    };
    let shake = if reduced_motion {
        (0.0, 0.0)
    } else {
        impact_shake(impact_age, impact_seed)
    };
    let stage_sweep = if snapshot.mode == GameMode::StageClear && !reduced_motion {
        let progress = (snapshot.wave_tick.min(90) as f32 / 90.0) * std::f32::consts::PI;
        progress.sin() * 2.0
    } else {
        0.0
    };
    CameraPlan {
        target: if active_chase {
            (snapshot.skiff.x, snapshot.skiff.y)
        } else {
            (0, 0)
        },
        perspective: active_chase,
        look_ahead,
        bank,
        shake,
        stage_sweep,
    }
}

fn velocity_look_ahead(snapshot: &GameSnapshot) -> (i32, i32) {
    let mut x = snapshot.skiff.vx as f32 / Q16_ONE * 6.0;
    let mut y = snapshot.skiff.vy as f32 / Q16_ONE * 6.0;
    let distance = x.hypot(y);
    if distance > MAX_LOOK_AHEAD {
        let scale = MAX_LOOK_AHEAD / distance;
        x *= scale;
        y *= scale;
    }
    ((x * Q16_ONE) as i32, (y * Q16_ONE) as i32)
}

fn velocity_bank(snapshot: &GameSnapshot) -> f32 {
    let angle = f32::from(snapshot.skiff.heading) / 65_536.0 * std::f32::consts::TAU;
    let vx = snapshot.skiff.vx as f32 / Q16_ONE;
    let vy = snapshot.skiff.vy as f32 / Q16_ONE;
    let lateral_speed = -vx * angle.sin() + vy * angle.cos();
    (lateral_speed / 0.20).clamp(-1.0, 1.0) * MAX_BANK_RADIANS
}

fn impact_shake(impact_age: Option<u8>, impact_seed: u64) -> (f32, f32) {
    let Some(age) = impact_age.filter(|age| *age < IMPACT_SHAKE_TICKS) else {
        return (0.0, 0.0);
    };
    let envelope = f32::from(IMPACT_SHAKE_TICKS - age) / f32::from(IMPACT_SHAKE_TICKS);
    let shake = seeded_shake(impact_seed, age);
    (shake.0 * envelope, shake.1 * envelope)
}

fn seeded_shake(seed: u64, age: u8) -> (f32, f32) {
    let phase = seed
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(u64::from(age) * 0x5851_f42d_4c95_7f2d);
    let signed = |value: u64| match value % 3 {
        0 => -1.0,
        1 => 0.0,
        _ => 1.0,
    };
    (
        signed(phase) * MAX_SHAKE_WORLD_UNITS,
        signed(phase.rotate_left(17)) * MAX_SHAKE_WORLD_UNITS,
    )
}
