use raylib::{
    LoadRenderTexture, RenderTexture, SetTextureFilter, TEXTURE_FILTER_BILINEAR,
    UnloadRenderTexture,
};

use super::QualityTier;

pub(super) struct BloomTargets {
    pub(super) first: RenderTexture,
    pub(super) second: RenderTexture,
}

impl BloomTargets {
    pub(super) fn new(width: i32, height: i32) -> Self {
        Self {
            first: target(width, height),
            second: target(width, height),
        }
    }

    pub(super) fn available(&self) -> bool {
        self.first.id != 0
            && self.first.texture.id != 0
            && self.second.id != 0
            && self.second.texture.id != 0
    }

    pub(super) fn unload(&self) {
        UnloadRenderTexture(self.first);
        UnloadRenderTexture(self.second);
    }
}

pub(super) struct PostTargets {
    pub(super) scene: RenderTexture,
    pub(super) quarter: Option<BloomTargets>,
    pub(super) half: Option<BloomTargets>,
    pub(super) reflection: Option<RenderTexture>,
    pub(super) size: (i32, i32),
}

impl PostTargets {
    pub(super) fn new(size: (i32, i32), requested: QualityTier) -> Self {
        Self {
            scene: target(size.0, size.1),
            quarter: (requested >= QualityTier::Medium)
                .then(|| BloomTargets::new(size.0 / 4, size.1 / 4)),
            half: (requested >= QualityTier::High)
                .then(|| BloomTargets::new(size.0 / 2, size.1 / 2)),
            reflection: (requested >= QualityTier::High).then(|| target(size.0 / 2, size.1 / 2)),
            size,
        }
    }

    pub(super) fn scene_available(&self) -> bool {
        self.scene.id != 0 && self.scene.texture.id != 0
    }

    pub(super) fn has_effect_targets(&self) -> bool {
        self.quarter.as_ref().is_some_and(BloomTargets::available)
            || self.half.as_ref().is_some_and(BloomTargets::available)
    }

    pub(super) fn reflection_available(&self) -> bool {
        self.reflection
            .is_some_and(|target| target.id != 0 && target.texture.id != 0)
    }

    pub(super) fn supports(&self, requested: QualityTier) -> bool {
        match requested {
            QualityTier::Low => true,
            QualityTier::Medium => self.quarter.as_ref().is_some_and(BloomTargets::available),
            QualityTier::High | QualityTier::Ultra => {
                self.half.as_ref().is_some_and(BloomTargets::available)
                    && self.reflection_available()
            }
        }
    }

    pub(super) fn unload(&self) {
        UnloadRenderTexture(self.scene);
        if let Some(quarter) = &self.quarter {
            quarter.unload();
        }
        if let Some(half) = &self.half {
            half.unload();
        }
        if let Some(reflection) = self.reflection {
            UnloadRenderTexture(reflection);
        }
    }
}

fn target(width: i32, height: i32) -> RenderTexture {
    let target = LoadRenderTexture(width.max(1), height.max(1));
    if target.texture.id != 0 {
        SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    }
    target
}
