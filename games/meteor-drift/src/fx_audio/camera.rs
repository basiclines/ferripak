use crate::gameplay::{GameMode, GameSnapshot};

const Q16_ONE: f32 = 65_536.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraTuning {
    pub look_ahead_gain: f32,
    pub max_look_ahead_units: f32,
    pub max_bank_radians: f32,
    pub bank_reference_speed: f32,
    pub max_shake_world_units: f32,
    pub impact_shake_ticks: u8,
    pub stage_sweep_duration_ticks: u32,
    pub stage_sweep_amplitude_units: f32,
    pub chase_target_follow_gain: f32,
    pub chase_height_units: f32,
    pub chase_trailing_distance_units: f32,
    pub chase_fov_degrees: f32,
    pub overhead_height_units: f32,
    pub overhead_fov_degrees: f32,
    pub ultra_spring_stiffness: f32,
    pub standard_spring_stiffness: f32,
    pub spring_damping: f32,
}

pub const CAMERA_TUNING: CameraTuning = CameraTuning {
    look_ahead_gain: 6.0,
    max_look_ahead_units: 1.5,
    max_bank_radians: 0.08,
    bank_reference_speed: 0.20,
    max_shake_world_units: 0.16,
    impact_shake_ticks: 12,
    stage_sweep_duration_ticks: 90,
    stage_sweep_amplitude_units: 2.0,
    chase_target_follow_gain: 0.25,
    chase_height_units: 36.0,
    chase_trailing_distance_units: 52.0,
    chase_fov_degrees: 42.0,
    overhead_height_units: 48.0,
    overhead_fov_degrees: 48.0,
    ultra_spring_stiffness: 0.08,
    standard_spring_stiffness: 0.16,
    spring_damping: 0.78,
};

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
        let duration = CAMERA_TUNING.stage_sweep_duration_ticks;
        let progress =
            (snapshot.wave_tick.min(duration) as f32 / duration as f32) * std::f32::consts::PI;
        progress.sin() * CAMERA_TUNING.stage_sweep_amplitude_units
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
    let mut x = snapshot.skiff.vx as f32 / Q16_ONE * CAMERA_TUNING.look_ahead_gain;
    let mut y = snapshot.skiff.vy as f32 / Q16_ONE * CAMERA_TUNING.look_ahead_gain;
    let distance = x.hypot(y);
    if distance > CAMERA_TUNING.max_look_ahead_units {
        let scale = CAMERA_TUNING.max_look_ahead_units / distance;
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
    (lateral_speed / CAMERA_TUNING.bank_reference_speed).clamp(-1.0, 1.0)
        * CAMERA_TUNING.max_bank_radians
}

fn impact_shake(impact_age: Option<u8>, impact_seed: u64) -> (f32, f32) {
    let Some(age) = impact_age.filter(|age| *age < CAMERA_TUNING.impact_shake_ticks) else {
        return (0.0, 0.0);
    };
    let envelope = f32::from(CAMERA_TUNING.impact_shake_ticks - age)
        / f32::from(CAMERA_TUNING.impact_shake_ticks);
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
        signed(phase) * CAMERA_TUNING.max_shake_world_units,
        signed(phase.rotate_left(17)) * CAMERA_TUNING.max_shake_world_units,
    )
}
