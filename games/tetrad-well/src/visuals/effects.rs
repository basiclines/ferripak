use crate::gameplay::{GameSnapshot, entities::GameEvent};

const PARTICLE_CAPACITY: usize = 96;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub life: u8,
    pub lifetime: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct VisualEffects {
    particles: [Particle; PARTICLE_CAPACITY],
    cursor: usize,
    flash_alpha: u8,
}

impl Default for VisualEffects {
    fn default() -> Self {
        Self {
            particles: [Particle::default(); PARTICLE_CAPACITY],
            cursor: 0,
            flash_alpha: 0,
        }
    }
}

impl VisualEffects {
    pub fn update(
        &mut self,
        events: u16,
        snapshot: &GameSnapshot,
        quality: super::FxQuality,
        reduced_motion: bool,
    ) {
        if reduced_motion {
            self.particles = [Particle::default(); PARTICLE_CAPACITY];
            self.flash_alpha = 0;
            return;
        }

        self.advance_particles();
        self.flash_alpha = self.flash_alpha.saturating_sub(3);
        let mut seed = (snapshot.frame as u32) ^ (events as u32).wrapping_mul(0x9E37_79B9);
        if events & GameEvent::Moved.flag() != 0 {
            self.spawn_burst(snapshot, 2, &mut seed, false, quality);
        }
        if events & (GameEvent::HardDrop.flag() | GameEvent::Locked.flag()) != 0 {
            self.spawn_burst(snapshot, 12, &mut seed, false, quality);
            self.flash_alpha = self.flash_alpha.max(20);
        }
        if events & GameEvent::LayerCleared.flag() != 0 {
            self.spawn_burst(snapshot, 28, &mut seed, true, quality);
            self.flash_alpha = self.flash_alpha.max(30);
        }
        if events & GameEvent::Cascade.flag() != 0 {
            self.spawn_burst(snapshot, 16, &mut seed, true, quality);
            self.flash_alpha = self.flash_alpha.max(24);
        }
        if events & GameEvent::Shockwave.flag() != 0 {
            self.spawn_burst(snapshot, 36, &mut seed, true, quality);
            self.flash_alpha = self.flash_alpha.max(28);
        }
        if events & GameEvent::StageAdvanced.flag() != 0 {
            self.spawn_burst(snapshot, 24, &mut seed, true, quality);
            self.flash_alpha = self.flash_alpha.max(32);
        }
    }

    fn advance_particles(&mut self) {
        for particle in &mut self.particles {
            if particle.life == 0 {
                continue;
            }
            particle.position[0] += particle.velocity[0];
            particle.position[1] += particle.velocity[1];
            particle.position[2] += particle.velocity[2];
            particle.velocity[1] -= 0.006;
            particle.life -= 1;
        }
    }

    fn spawn_burst(
        &mut self,
        snapshot: &GameSnapshot,
        requested: usize,
        seed: &mut u32,
        ring: bool,
        quality: super::FxQuality,
    ) {
        let center = snapshot.active.map_or([0.0, 7.5, 0.0], |piece| {
            [
                piece.anchor.x as f32 - 3.5,
                piece.anchor.y as f32 + 0.5,
                piece.anchor.z as f32 - 3.5,
            ]
        });
        let available = quality
            .particle_budget()
            .saturating_sub(self.particle_count());
        for index in 0..requested.min(available) {
            let angle = index as f32 * 2.399_963_1 + random_unit(seed) * 0.4;
            let speed = if ring {
                0.035 + random_unit(seed) * 0.055
            } else {
                0.018 + random_unit(seed) * 0.03
            };
            let velocity = [
                angle.cos() * speed,
                0.025 + random_unit(seed) * 0.055,
                angle.sin() * speed,
            ];
            self.particles[self.cursor] = Particle {
                position: center,
                velocity,
                life: 18 + (random_next(seed) % 14) as u8,
                lifetime: 32,
            };
            self.cursor = (self.cursor + 1) % self.particles.len();
        }
    }

    pub fn particles(&self) -> impl Iterator<Item = &Particle> {
        self.particles.iter().filter(|particle| particle.life > 0)
    }

    pub fn particle_count(&self) -> usize {
        self.particles().count()
    }

    pub const fn flash_alpha(&self) -> u8 {
        self.flash_alpha
    }
}

fn random_unit(seed: &mut u32) -> f32 {
    (random_next(seed) as f32) / u32::MAX as f32
}

fn random_next(seed: &mut u32) -> u32 {
    *seed = (*seed).max(1);
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}
