#[cfg(target_arch = "wasm32")]
use raylib::*;

use crate::gameplay::GameSnapshot;

#[cfg(target_arch = "wasm32")]
use super::{QualityTier, effects::ImpactEffects, hud, meshes::Meshes, postfx::PostFx};

#[cfg(not(target_arch = "wasm32"))]
pub struct Scene;

#[cfg(not(target_arch = "wasm32"))]
impl Scene {
    pub fn new() -> Self {
        Self
    }

    pub fn reset(&mut self) {}

    pub fn draw(&mut self, snapshot: &GameSnapshot, quality: super::QualityTier) {
        let _ = (snapshot, quality);
    }
}

#[cfg(target_arch = "wasm32")]
unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}

#[cfg(target_arch = "wasm32")]
struct Lighting {
    shader: Shader,
    valid: bool,
    advanced: bool,
    eye: i32,
    sky: i32,
    emissive: i32,
    metallic: i32,
    mirror: i32,
    grid: i32,
    reflection: i32,
    point_positions: [i32; 3],
    point_colors: [i32; 3],
    point_count: i32,
}

#[cfg(target_arch = "wasm32")]
impl Lighting {
    fn new() -> Self {
        let shader = LoadShaderFromMemory(
            Some(super::shaders::LIT_VERTEX),
            super::shaders::LIT_FRAGMENT,
        );
        let location = |name| GetShaderLocation(shader, name);
        let eye = location(c"eye");
        let sky = location(c"skyColor");
        let emissive = location(c"emissive");
        let metallic = location(c"metallic");
        let mirror = location(c"mirror");
        let grid = location(c"gridStrength");
        let reflection = location(c"reflectionEnabled");
        let point_positions = [
            location(c"pointPosition0"),
            location(c"pointPosition1"),
            location(c"pointPosition2"),
        ];
        let point_colors = [
            location(c"pointColor0"),
            location(c"pointColor1"),
            location(c"pointColor2"),
        ];
        let point_count = location(c"pointCount");
        let advanced = [
            eye,
            sky,
            emissive,
            metallic,
            mirror,
            grid,
            reflection,
            point_count,
        ]
        .into_iter()
        .all(|value| value >= 0)
            && point_positions.into_iter().all(|value| value >= 0)
            && point_colors.into_iter().all(|value| value >= 0);
        if advanced {
            return Self {
                shader,
                valid: true,
                advanced,
                eye,
                sky,
                emissive,
                metallic,
                mirror,
                grid,
                reflection,
                point_positions,
                point_colors,
                point_count,
            };
        }

        unsafe { unload_shader(shader) };
        let shader = LoadShaderFromMemory(
            Some(super::shaders::BASELINE_VERTEX),
            super::shaders::BASELINE_FRAGMENT,
        );
        let sky = GetShaderLocation(shader, c"skyColor");
        let eye = GetShaderLocation(shader, c"eye");
        Self {
            shader,
            valid: sky >= 0 && eye >= 0,
            advanced: false,
            eye,
            sky,
            emissive: -1,
            metallic: -1,
            mirror: -1,
            grid: -1,
            reflection: -1,
            point_positions: [-1; 3],
            point_colors: [-1; 3],
            point_count: -1,
        }
    }

    fn frame(&self, camera: Camera3D, sky: u32, snapshot: &GameSnapshot, tier: QualityTier) {
        if !self.valid {
            return;
        }
        SetShaderValue(
            self.shader,
            self.eye,
            &[camera.position.x, camera.position.y, camera.position.z],
        );
        if !self.advanced {
            SetShaderValue(self.shader, self.sky, &display_color(sky));
            return;
        }
        SetShaderValue(self.shader, self.sky, &linear_color(sky));
        SetShaderValue(
            self.shader,
            self.metallic,
            &(if tier == QualityTier::Ultra {
                0.72
            } else {
                0.08
            }),
        );
        SetShaderValue(
            self.shader,
            self.grid,
            &(if tier == QualityTier::Low { 0.32 } else { 0.7 }),
        );
        SetShaderValue(self.shader, self.mirror, &1.0f32);
        SetShaderValue(
            self.shader,
            self.reflection,
            &(if tier == QualityTier::High || tier == QualityTier::Ultra {
                1.0
            } else {
                0.0
            }),
        );
        let mut lights = [([0.0; 3], [0.0; 3]); 3];
        let bolts = snapshot
            .entities
            .enemy_bolts
            .iter()
            .chain(snapshot.entities.player_bolts.iter())
            .filter(|bolt| bolt.active)
            .take(3);
        let mut count = 0;
        for (index, bolt) in bolts.enumerate() {
            lights[index] = (
                [bolt.x_q8 as f32 / 256.0, 0.6, bolt.z_q8 as f32 / 256.0],
                polarity_color(bolt.polarity),
            );
            count += 1;
        }
        let enabled = match tier {
            QualityTier::Low => 0,
            QualityTier::Medium => count.min(1),
            QualityTier::High | QualityTier::Ultra => count,
        };
        for index in 0..3 {
            SetShaderValue(self.shader, self.point_positions[index], &lights[index].0);
            SetShaderValue(self.shader, self.point_colors[index], &lights[index].1);
        }
        SetShaderValue(self.shader, self.point_count, &(enabled as f32));
        self.emission([0.0; 3]);
    }

    fn emission(&self, value: [f32; 3]) {
        if self.advanced {
            SetShaderValue(self.shader, self.emissive, &value);
        }
    }

    fn mirror(&self, value: f32) {
        if self.advanced {
            SetShaderValue(self.shader, self.mirror, &value);
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for Lighting {
    fn drop(&mut self) {
        unsafe { unload_shader(self.shader) };
    }
}

#[cfg(target_arch = "wasm32")]
pub struct Scene {
    meshes: Meshes,
    lighting: Lighting,
    postfx: PostFx,
    frame: u32,
    last_requested: QualityTier,
    fallback_reported: bool,
    impact_effects: ImpactEffects,
}

#[cfg(target_arch = "wasm32")]
impl Scene {
    pub fn new() -> Self {
        let lighting = Lighting::new();
        let meshes = Meshes::new(lighting.shader);
        Self {
            meshes,
            lighting,
            postfx: PostFx::new(screen_width(), screen_height()),
            frame: 0,
            last_requested: QualityTier::High,
            fallback_reported: false,
            impact_effects: ImpactEffects::default(),
        }
    }

    pub fn reset(&mut self) {
        self.frame = 0;
        self.impact_effects.reset();
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot, requested: QualityTier) {
        self.frame = self.frame.wrapping_add(1);
        self.postfx.resize(screen_width(), screen_height());
        self.impact_effects.track(snapshot);
        let active = self.active_quality(requested);
        if requested != self.last_requested {
            self.fallback_reported = false;
            self.last_requested = requested;
        }
        let Some(active) = active else {
            if !self.fallback_reported {
                ferripak::trace("Starfall Bastion FX render failure: no valid lighting shader");
                self.fallback_reported = true;
            }
            BeginDrawing();
            ClearBackground(Color::hex(0x07111d));
            hud::draw_failure(requested);
            EndDrawing();
            self.impact_effects.advance();
            return;
        };
        if active != requested && !self.fallback_reported {
            ferripak::trace(&format!(
                "Starfall Bastion FX fallback: requested {}, active {}",
                requested.label(),
                active.label()
            ));
            self.fallback_reported = true;
        }

        let palette = stage_palette(snapshot.progression.stage);
        let camera = camera();
        self.lighting.frame(camera, palette.sky, snapshot, active);
        BeginDrawing();
        if matches!(active, QualityTier::High | QualityTier::Ultra) {
            self.draw_reflection(snapshot, camera, active, palette.sky);
        }
        if active == QualityTier::Low {
            self.meshes
                .draw_world(snapshot, active, self.frame, camera, palette, false);
        } else {
            self.postfx.begin_scene();
            self.meshes
                .draw_world(snapshot, active, self.frame, camera, palette, true);
            self.postfx.end_scene();
            let shockwave = if active == QualityTier::Ultra {
                self.impact_effects.shockwave_pass()
            } else {
                None
            };
            self.postfx.finish(active, shockwave);
        }
        hud::draw(snapshot, requested, active, self.frame);
        EndDrawing();
        self.impact_effects.advance();
    }

    fn draw_reflection(
        &mut self,
        snapshot: &GameSnapshot,
        camera: Camera3D,
        tier: QualityTier,
        sky: u32,
    ) {
        self.postfx.begin_reflection_target(sky);
        BeginMode3D(camera);
        rlDisableBackfaceCulling();
        rlPushMatrix();
        rlTranslatef(0.0, -1.1, 0.0);
        rlScalef(1.0, -1.0, 1.0);
        self.lighting.mirror(-1.0);
        self.meshes.draw_reflected_objects(
            snapshot,
            tier,
            self.frame,
            stage_palette(snapshot.progression.stage),
        );
        self.lighting.mirror(1.0);
        rlPopMatrix();
        rlEnableBackfaceCulling();
        EndMode3D();
        self.postfx.end_reflection();
        self.meshes.set_reflection(self.postfx.reflection());
    }

    fn active_quality(&self, requested: QualityTier) -> Option<QualityTier> {
        if !self.lighting.valid {
            return None;
        }
        let direct_ready = self.lighting.valid;
        let medium_ready = self.lighting.advanced && self.postfx.medium_ready();
        let high_ready = medium_ready && self.postfx.high_ready();
        let ultra_ready = high_ready && self.postfx.ultra_ready() && self.meshes.ultra_ready();
        match requested {
            QualityTier::Ultra if ultra_ready => Some(QualityTier::Ultra),
            QualityTier::Ultra if high_ready => Some(QualityTier::High),
            QualityTier::Ultra if medium_ready => Some(QualityTier::Medium),
            QualityTier::High if high_ready => Some(QualityTier::High),
            QualityTier::High if medium_ready => Some(QualityTier::Medium),
            QualityTier::Medium if medium_ready => Some(QualityTier::Medium),
            _ if direct_ready => Some(QualityTier::Low),
            _ => None,
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn camera() -> Camera3D {
    Camera3D {
        position: vec3(0.0, 20.0, -29.0),
        target: vec3(0.0, 0.0, 2.0),
        up: vec3(0.0, 1.0, 0.0),
        fovy: 44.0,
        projection: CAMERA_PERSPECTIVE,
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub sky: u32,
    pub deck: u32,
    pub bastion: u32,
    pub solar: u32,
    pub void: u32,
    pub enemy: u32,
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn stage_palette(stage: u8) -> Palette {
    match (stage.saturating_sub(1)) % 4 {
        0 => Palette {
            sky: 0x091426,
            deck: 0x101f32,
            bastion: 0x334557,
            solar: 0xffc56a,
            void: 0x59d9ff,
            enemy: 0xff627e,
        },
        1 => Palette {
            sky: 0x160f2d,
            deck: 0x1d1838,
            bastion: 0x554263,
            solar: 0xffd171,
            void: 0x79aaff,
            enemy: 0xff6fae,
        },
        2 => Palette {
            sky: 0x081d24,
            deck: 0x102a32,
            bastion: 0x36575a,
            solar: 0xffbb72,
            void: 0x54f0ca,
            enemy: 0xff705f,
        },
        _ => Palette {
            sky: 0x201321,
            deck: 0x2a1b29,
            bastion: 0x65414a,
            solar: 0xffd38c,
            void: 0x8ddcff,
            enemy: 0xff7c5e,
        },
    }
}

#[cfg(target_arch = "wasm32")]
fn linear_color(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((rgb >> shift) & 255) as f32 / 255.0).powf(2.2))
}

#[cfg(target_arch = "wasm32")]
fn display_color(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32 / 255.0)
}

#[cfg(target_arch = "wasm32")]
fn polarity_color(polarity: crate::gameplay::Polarity) -> [f32; 3] {
    match polarity {
        crate::gameplay::Polarity::Solar => [1.0, 0.42, 0.08],
        crate::gameplay::Polarity::Void => [0.08, 0.58, 1.0],
    }
}
