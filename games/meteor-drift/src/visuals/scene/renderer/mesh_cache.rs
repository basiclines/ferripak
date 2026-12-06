use raylib::*;

use crate::visuals::meshes as profiles;

use super::{Renderer, Tier, helpers::model};

impl Renderer {
    pub(super) fn ensure_meshes(&mut self) {
        if matches!(self.presentation.tier, Tier::High | Tier::Ultra)
            && self.meshes.sphere_high.is_none()
        {
            self.meshes.sphere_high = Some(model(
                GenMeshSphere(0.5, 8, 12),
                self.lit.shader,
                self.lit.valid,
            ));
        }
    }

    pub(super) fn ensure_meteor_meshes(&mut self) {
        let tier = self.presentation.tier.quality();
        for size in [
            profiles::MeteorSize::Large,
            profiles::MeteorSize::Medium,
            profiles::MeteorSize::Small,
        ] {
            let profile = profiles::profile(size, tier);
            let index = profiles::cache_index(profile, tier);
            if self.meshes.meteors[index].is_some() {
                continue;
            }
            let geometry = profiles::geometry(profile, tier);
            self.meshes.meteors[index] = Some(model(
                upload_mesh(
                    &geometry.positions,
                    &geometry.normals,
                    &geometry.texcoords,
                    None,
                    None,
                ),
                self.lit.shader,
                self.lit.valid,
            ));
        }
    }
}
