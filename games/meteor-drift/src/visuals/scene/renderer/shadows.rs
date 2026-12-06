use raylib::*;

use crate::gameplay::GameSnapshot;
use crate::visuals::postfx;

use super::{Renderer, Tier, pass, world};

const SIZE: i32 = 512;
const EXTENT: f32 = 28.0;

pub(super) struct SoftShadows {
    mask: RenderTexture,
    horizontal: RenderTexture,
    blurred: RenderTexture,
}

impl SoftShadows {
    fn new() -> Self {
        Self {
            mask: target(),
            horizontal: target(),
            blurred: target(),
        }
    }

    fn valid(&self) -> bool {
        [self.mask, self.horizontal, self.blurred]
            .into_iter()
            .all(|target| target.id != 0 && target.texture.id != 0)
    }

    pub(super) fn render(&self, snapshot: &GameSnapshot, blur: Shader, direction: i32) {
        BeginTextureMode(self.mask);
        ClearBackground(Color::WHITE);
        BeginBlendMode(BLEND_ALPHA);
        shadow(world(snapshot.skiff.x), world(snapshot.skiff.y), 1.3);
        for meteor in snapshot.meteors.iter().filter(|meteor| meteor.anchor) {
            shadow(world(meteor.x), world(meteor.y), 2.8);
        }
        EndBlendMode();
        EndTextureMode();
        SetShaderValue(blur, direction, &[1.0 / SIZE as f32, 0.0]);
        pass(self.horizontal, blur, self.mask.texture);
        SetShaderValue(blur, direction, &[0.0, 1.0 / SIZE as f32]);
        pass(self.blurred, blur, self.horizontal.texture);
    }

    pub(super) fn texture(&self) -> Texture {
        self.blurred.texture
    }

    pub(super) fn unload(self) {
        UnloadRenderTexture(self.mask);
        UnloadRenderTexture(self.horizontal);
        UnloadRenderTexture(self.blurred);
    }
}

fn target() -> RenderTexture {
    let target = LoadRenderTexture(SIZE, SIZE);
    if target.texture.id != 0 {
        SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    }
    target
}

fn shadow(x: f32, z: f32, radius: f32) {
    let scale = SIZE as f32 / (EXTENT * 2.0);
    let px = ((x + EXTENT) * scale).round() as i32;
    let py = ((EXTENT - z) * scale).round() as i32;
    for (spread, opacity) in [(1.8, 24), (1.3, 38), (1.0, 58)] {
        let size = (radius * spread * scale).round().max(1.0);
        DrawCircle(
            px,
            py,
            size,
            Color {
                a: opacity,
                ..Color::BLACK
            },
        );
    }
}

impl Renderer {
    pub(super) fn prepare_shadows(&mut self) {
        if !postfx::plan(self.presentation.tier.quality()).soft_shadows || self.shadows.is_some() {
            return;
        }
        let shadows = SoftShadows::new();
        if !shadows.valid() || !self.lit.valid || self.lit.shadow_strength < 0 {
            shadows.unload();
            self.presentation.tier = Tier::High;
            if !self.presentation.fallback_reported {
                ferripak::trace("Meteor Drift: Ultra soft-shadow map unavailable; using FX HIGH");
                self.presentation.fallback_reported = true;
            }
            return;
        }
        self.meshes
            .floor
            .set_texture(MATERIAL_MAP_SPECULAR, shadows.texture());
        self.shadows = Some(shadows);
    }
}
