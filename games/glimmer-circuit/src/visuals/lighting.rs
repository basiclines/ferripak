use crate::gameplay::{GameSnapshot, entities::Position};
use raylib::*;

use super::{QualityTier, effects::Effects, meshes, palette, postfx, shaders};

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn unload_shader(shader: Shader);
}

pub(super) struct Lighting {
    pub(super) shader: Option<Shader>,
    pub(super) valid: bool,
    pub(super) variant: shaders::ShaderVariant,
    eye: i32,
    sky: i32,
    emission: i32,
    metallic: i32,
    fresnel: i32,
    mirror: i32,
    fog_start: i32,
    fog_end: i32,
    point_positions: [i32; 4],
    point_colors: [i32; 4],
    point_count: i32,
}

impl Lighting {
    pub(super) fn new() -> Self {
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
        let point_positions = [
            GetShaderLocation(shader, c"pointPosition0"),
            GetShaderLocation(shader, c"pointPosition1"),
            GetShaderLocation(shader, c"pointPosition2"),
            GetShaderLocation(shader, c"pointPosition3"),
        ];
        let point_colors = [
            GetShaderLocation(shader, c"pointColor0"),
            GetShaderLocation(shader, c"pointColor1"),
            GetShaderLocation(shader, c"pointColor2"),
            GetShaderLocation(shader, c"pointColor3"),
        ];
        let point_count = GetShaderLocation(shader, c"pointCount");
        if locations.into_iter().all(|location| location >= 0)
            && point_positions.into_iter().all(|location| location >= 0)
            && point_colors.into_iter().all(|location| location >= 0)
            && point_count >= 0
        {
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
                point_positions,
                point_colors,
                point_count,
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
            point_positions: [-1; 4],
            point_colors: [-1; 4],
            point_count: -1,
        }
    }

    pub(super) fn frame(
        &self,
        camera: Camera3D,
        colors: meshes::Palette,
        snapshot: &GameSnapshot,
        tier: QualityTier,
        effects: &Effects,
    ) {
        let Some(shader) = self.shader else {
            return;
        };
        SetShaderValue(
            shader,
            self.eye,
            &[camera.position.x, camera.position.y, camera.position.z],
        );
        SetShaderValue(shader, self.sky, &palette::linear(colors.sky));
        SetShaderValue(shader, self.emission, &[0.0_f32; 3]);
        SetShaderValue(shader, self.metallic, &0.12_f32);
        SetShaderValue(shader, self.fresnel, &0.08_f32);
        SetShaderValue(shader, self.mirror, &1.0_f32);
        SetShaderValue(shader, self.fog_start, &18.0_f32);
        SetShaderValue(shader, self.fog_end, &32.0_f32);
        let lights = point_light_sources(snapshot, colors, effects);
        for (index, light) in lights.iter().enumerate() {
            SetShaderValue(shader, self.point_positions[index], &light.position);
            SetShaderValue(shader, self.point_colors[index], &light.color);
        }
        SetShaderValue(
            shader,
            self.point_count,
            &(postfx::plan_for(tier).point_lights as f32),
        );
    }

    pub(super) fn material(&self, emission: [f32; 3], metallic: f32, fresnel: f32) {
        if let Some(shader) = self.shader {
            SetShaderValue(shader, self.emission, &emission);
            SetShaderValue(shader, self.metallic, &metallic);
            SetShaderValue(shader, self.fresnel, &fresnel);
        }
    }

    pub(super) fn mirror(&self, value: f32) {
        if let Some(shader) = self.shader {
            SetShaderValue(shader, self.mirror, &value);
        }
    }
}

impl Drop for Lighting {
    fn drop(&mut self) {
        if let Some(shader) = self.shader {
            unsafe { unload_shader(shader) };
        }
    }
}

struct PointLight {
    position: [f32; 3],
    color: [f32; 3],
}

fn point_light_sources(
    snapshot: &GameSnapshot,
    colors: meshes::Palette,
    effects: &Effects,
) -> [PointLight; 4] {
    let player = snapshot.player.position;
    let gate = snapshot.objectives.gate_position;
    let hunter = snapshot.enemies.hunter_positions[..snapshot.enemies.hunter_count as usize]
        .iter()
        .min_by_key(|position| player.distance_squared(**position))
        .copied()
        .unwrap_or(player);
    let dew = snapshot
        .objectives
        .light_positions
        .iter()
        .enumerate()
        .filter(|(index, _)| !effects.is_collected(*index))
        .min_by_key(|(_, position)| player.distance_squared(**position))
        .map_or(player, |(_, position)| *position);
    [
        point_light(player, 1.8, colors.accent),
        point_light(gate, 1.4, colors.gate_open),
        point_light(hunter, 1.25, colors.sprite_wing),
        point_light(dew, 1.1, colors.dew),
    ]
}

fn point_light(position: Position, height: f32, color: u32) -> PointLight {
    let (x, z) = meshes::world_position(position);
    PointLight {
        position: [x, height, z],
        color: palette::linear(color),
    }
}
