use crate::gameplay::GameSnapshot;

use super::QualityTier;

#[cfg(target_arch = "wasm32")]
use crate::{
    fx_audio::camera,
    gameplay::{
        entities::Position,
        stages::{self, Board},
    },
};

#[cfg(target_arch = "wasm32")]
use raylib::*;

#[cfg(target_arch = "wasm32")]
use super::{effects::Effects, hud, meshes, palette, postfx::PostFx, shaders};

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct Scene;

#[cfg(not(target_arch = "wasm32"))]
impl Scene {
    pub fn new() -> Self {
        Self
    }

    pub fn draw(&mut self, _snapshot: &GameSnapshot, _quality_tier: QualityTier) {}
}

#[cfg(target_arch = "wasm32")]
unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}

#[cfg(target_arch = "wasm32")]
struct Lighting {
    shader: Option<Shader>,
    valid: bool,
    variant: shaders::ShaderVariant,
    eye: i32,
    sky: i32,
    emission: i32,
    metallic: i32,
    fresnel: i32,
    mirror: i32,
    fog_start: i32,
    fog_end: i32,
}

#[cfg(target_arch = "wasm32")]
impl Lighting {
    fn new() -> Self {
        // Linux requests GLES2; macOS exposes GLES2 through its Vulkan compatibility layer.
        let variant = shaders::ShaderVariant::Gles2;
        let sources = shaders::lit_sources(variant);
        let shader = LoadShaderFromMemory(Some(sources.vertex), sources.fragment);
        let locations = [
            GetShaderLocation(shader, c"eye"),
            GetShaderLocation(shader, c"skyColor"),
            GetShaderLocation(shader, c"emission"),
            GetShaderLocation(shader, c"metallic"),
            GetShaderLocation(shader, c"fresnel"),
            GetShaderLocation(shader, c"mirror"),
            GetShaderLocation(shader, c"fogStart"),
            GetShaderLocation(shader, c"fogEnd"),
        ];
        if locations.into_iter().all(|location| location >= 0) {
            return Self {
                shader: Some(shader),
                valid: true,
                variant,
                eye: locations[0],
                sky: locations[1],
                emission: locations[2],
                metallic: locations[3],
                fresnel: locations[4],
                mirror: locations[5],
                fog_start: locations[6],
                fog_end: locations[7],
            };
        }
        unsafe { unload_shader(shader) };
        Self::unavailable(variant)
    }

    fn unavailable(variant: shaders::ShaderVariant) -> Self {
        Self {
            shader: None,
            valid: false,
            variant,
            eye: -1,
            sky: -1,
            emission: -1,
            metallic: -1,
            fresnel: -1,
            mirror: -1,
            fog_start: -1,
            fog_end: -1,
        }
    }

    fn frame(&self, camera: Camera3D, palette: meshes::Palette) {
        let Some(shader) = self.shader else {
            return;
        };
        SetShaderValue(
            shader,
            self.eye,
            &[camera.position.x, camera.position.y, camera.position.z],
        );
        SetShaderValue(shader, self.sky, &palette::linear(palette.sky));
        SetShaderValue(shader, self.emission, &[0.0_f32; 3]);
        SetShaderValue(shader, self.metallic, &0.12_f32);
        SetShaderValue(shader, self.fresnel, &0.08_f32);
        SetShaderValue(shader, self.mirror, &1.0_f32);
        SetShaderValue(shader, self.fog_start, &18.0_f32);
        SetShaderValue(shader, self.fog_end, &32.0_f32);
    }

    fn material(&self, emission: [f32; 3], metallic: f32, fresnel: f32) {
        if let Some(shader) = self.shader {
            SetShaderValue(shader, self.emission, &emission);
            SetShaderValue(shader, self.metallic, &metallic);
            SetShaderValue(shader, self.fresnel, &fresnel);
        }
    }

    fn mirror(&self, value: f32) {
        if let Some(shader) = self.shader {
            SetShaderValue(shader, self.mirror, &value);
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for Lighting {
    fn drop(&mut self) {
        if let Some(shader) = self.shader {
            unsafe { unload_shader(shader) };
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub struct Scene {
    meshes: meshes::Meshes,
    postfx: PostFx,
    lighting: Lighting,
    board: Board,
    board_key: (u8, u8),
    frame: u32,
    requested: QualityTier,
    fallback_reported: bool,
    effects: Effects,
}

#[cfg(target_arch = "wasm32")]
impl Scene {
    pub fn new() -> Self {
        let lighting = Lighting::new();
        let postfx = PostFx::new(screen_width(), screen_height(), lighting.variant);
        let shadow_shader = postfx.shadow_shader();
        let meshes = meshes::Meshes::new(lighting.shader, shadow_shader);
        Self {
            meshes,
            postfx,
            lighting,
            board: Board::generated(stages::wave_seed(
                stages::stage_seed(stages::BASE_SEED, 1),
                1,
            )),
            board_key: (1, 1),
            frame: 0,
            requested: QualityTier::High,
            fallback_reported: false,
            effects: Effects::new(),
        }
    }

    pub fn draw(&mut self, snapshot: &GameSnapshot, requested: QualityTier) {
        self.frame = self.frame.wrapping_add(1);
        self.update_board(snapshot);
        self.effects.update(snapshot);
        self.postfx.resize(screen_width(), screen_height());
        let active = self.postfx.active_tier(requested, self.lighting.valid);
        if requested != self.requested {
            self.requested = requested;
            self.fallback_reported = false;
        }
        if requested != active && !self.fallback_reported {
            ferripak::trace(&format!(
                "Glimmer Circuit FX fallback: requested {}, active {}",
                requested.label(),
                active.label()
            ));
            self.fallback_reported = true;
        }

        let stage_colors = palette::for_stage(snapshot.run.stage, snapshot.run.wave);
        let camera = scene_camera(snapshot, self.effects.shake, self.frame);
        self.lighting.frame(camera, stage_colors);
        BeginDrawing();
        if active == QualityTier::Low {
            self.draw_world(snapshot, active, stage_colors, camera);
        } else {
            self.postfx.begin_scene();
            self.draw_world(snapshot, active, stage_colors, camera);
            self.postfx.end_scene();
            self.postfx.finish(active);
        }
        hud::draw(snapshot, requested, active);
        EndDrawing();
    }

    fn update_board(&mut self, snapshot: &GameSnapshot) {
        let key = (snapshot.run.stage, snapshot.run.wave);
        if self.board_key != key {
            let stage = stages::stage_seed(stages::BASE_SEED, key.0.max(1));
            self.board = Board::generated(stages::wave_seed(stage, key.1.max(1)));
            self.board_key = key;
            self.effects.reset_wave();
        }
    }

    fn draw_world(
        &self,
        snapshot: &GameSnapshot,
        tier: QualityTier,
        palette: meshes::Palette,
        camera: Camera3D,
    ) {
        ClearBackground(Color::hex(palette.sky));
        BeginMode3D(camera);
        self.draw_reflections(snapshot, tier, palette);
        self.lighting.material(
            if tier == QualityTier::Ultra {
                [0.18, 0.24, 0.28]
            } else {
                [0.0; 3]
            },
            if tier == QualityTier::Ultra {
                0.68
            } else {
                0.12
            },
            if tier == QualityTier::Ultra {
                0.78
            } else {
                0.08
            },
        );
        self.meshes
            .draw_board(&self.board, tier, self.frame, palette);
        self.effects
            .draw_contact_shadows(snapshot, tier, &self.meshes);
        self.draw_entities(snapshot, tier, palette);
        self.lighting.material([0.3, 0.52, 0.14], 0.16, 0.3);
        self.effects.draw_sparks(tier, &self.meshes);
        EndMode3D();
    }

    fn draw_reflections(
        &self,
        snapshot: &GameSnapshot,
        tier: QualityTier,
        palette: meshes::Palette,
    ) {
        if !matches!(tier, QualityTier::High | QualityTier::Ultra) {
            return;
        }
        self.lighting.mirror(-1.0);
        rlDisableDepthMask();
        rlDisableBackfaceCulling();
        rlPushMatrix();
        rlScalef(1.0, -1.0, 1.0);
        self.draw_entities(snapshot, tier, palette);
        rlPopMatrix();
        rlEnableBackfaceCulling();
        rlEnableDepthMask();
        self.lighting.mirror(1.0);
    }

    fn draw_entities(&self, snapshot: &GameSnapshot, tier: QualityTier, palette: meshes::Palette) {
        self.lighting.material(
            [0.18, 0.52, 0.40],
            if tier == QualityTier::Ultra {
                0.42
            } else {
                0.08
            },
            if tier == QualityTier::Ultra {
                0.48
            } else {
                0.05
            },
        );
        let lights = snapshot
            .objectives
            .light_positions
            .iter()
            .enumerate()
            .filter_map(|(index, position)| {
                (!self.effects.is_collected(index)).then_some(*position)
            })
            .collect::<Vec<_>>();
        let hunters =
            snapshot.enemies.hunter_positions[..snapshot.enemies.hunter_count as usize].to_vec();
        let ribbon = snapshot.objectives.ribbon.map(|value| {
            (
                value.origin,
                value.heading,
                value.length,
                value.ticks_remaining as f32 / 150.0,
            )
        });
        self.meshes.draw_entities(
            snapshot.player.position,
            snapshot.player.heading,
            &hunters,
            &lights,
            snapshot.objectives.gate_position,
            snapshot.objectives.gate_charge,
            snapshot.objectives.gate_open,
            ribbon,
            snapshot.enemies.warden_plates,
            tier,
            self.frame,
            palette,
        );
    }
}

#[cfg(target_arch = "wasm32")]
fn scene_camera(snapshot: &GameSnapshot, shake: f32, frame: u32) -> Camera3D {
    let intent = camera::intent_for(snapshot);
    let focus = Position::new(intent.focus_x, intent.focus_y);
    let (x, z) = meshes::world_position(focus);
    let (dx, dz) = snapshot.player.heading.delta();
    let (mut position, target, fovy) = match intent.mode {
        camera::CameraMode::ArcadeOverhead => (vec3(0.0, 33.0, 27.0), vec3(0.0, 0.0, 0.0), 44.0),
        camera::CameraMode::DynamicChase => (
            vec3(x - dx as f32 * 7.0, 14.0, z - dz as f32 * 7.0),
            vec3(x, 0.4, z),
            49.0,
        ),
    };
    position.x += shake * 0.12 * (frame as f32 * 0.91).sin();
    position.y += shake * 0.04 * (frame as f32 * 0.73).cos();
    Camera3D {
        position,
        target,
        up: vec3(0.0, 1.0, 0.0),
        fovy,
        projection: CAMERA_PERSPECTIVE,
    }
}
