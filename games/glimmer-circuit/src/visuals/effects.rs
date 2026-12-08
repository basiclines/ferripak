use crate::gameplay::GameSnapshot;

use super::{QualityTier, meshes, palette};

#[cfg(target_arch = "wasm32")]
mod tuning;

#[cfg(target_arch = "wasm32")]
pub struct Effects {
    previous_lights: u8,
    previous_hearts: u8,
    collected_lights: [bool; 12],
    sparks: Vec<Spark>,
    random: u32,
    pub shake: f32,
    priming: bool,
}

#[cfg(target_arch = "wasm32")]
struct Spark {
    position: [f32; 3],
    velocity: [f32; 3],
    life: f32,
    color: u32,
}

#[cfg(target_arch = "wasm32")]
impl Effects {
    pub fn new() -> Self {
        Self {
            previous_lights: 0,
            previous_hearts: 3,
            collected_lights: [false; 12],
            sparks: Vec::with_capacity(tuning::SPARK_CAPACITY),
            random: 0x474c_4341,
            shake: tuning::SHAKE_INITIAL,
            priming: true,
        }
    }

    pub fn reset_wave(&mut self) {
        self.previous_lights = 0;
        self.collected_lights = [false; 12];
        self.priming = true;
    }

    pub fn is_collected(&self, index: usize) -> bool {
        self.collected_lights[index]
    }

    pub fn update(&mut self, snapshot: &GameSnapshot) {
        let collected = snapshot.objectives.dew_lights.min(12);
        if self.priming || collected < self.previous_lights {
            self.collected_lights = [false; 12];
            for _ in 0..collected {
                self.mark_nearest_collected(snapshot);
            }
            self.priming = false;
        } else if collected > self.previous_lights {
            for _ in self.previous_lights..collected {
                self.mark_nearest_collected(snapshot);
            }
            self.burst(snapshot);
        }

        self.shake = if snapshot.player.hearts < self.previous_hearts {
            tuning::SHAKE_ON_HIT
        } else {
            self.shake * tuning::SHAKE_DAMPING
        };
        for spark in &mut self.sparks {
            spark.velocity[1] -= tuning::SPARK_GRAVITY;
            for axis in 0..3 {
                spark.position[axis] += spark.velocity[axis];
            }
            spark.life -= tuning::SPARK_LIFETIME_STEP;
        }
        self.sparks.retain(|spark| spark.life > 0.0);
        if self.sparks.len() > tuning::SPARK_CAPACITY {
            self.sparks
                .drain(..self.sparks.len() - tuning::SPARK_CAPACITY);
        }
        self.previous_lights = collected;
        self.previous_hearts = snapshot.player.hearts;
    }

    pub fn draw_contact_shadows(
        &self,
        snapshot: &GameSnapshot,
        tier: QualityTier,
        meshes: &meshes::Meshes,
    ) {
        if tier != QualityTier::Ultra {
            return;
        }
        let (x, z) = meshes::world_position(snapshot.player.position);
        meshes.draw_shadow(
            x,
            z,
            tuning::PLAYER_SHADOW_SIZE,
            tuning::PLAYER_SHADOW_ALPHA,
        );
        for position in snapshot
            .enemies
            .hunter_positions
            .iter()
            .take(snapshot.enemies.hunter_count as usize)
        {
            let (x, z) = meshes::world_position(*position);
            meshes.draw_shadow(
                x,
                z,
                tuning::HUNTER_SHADOW_SIZE,
                tuning::HUNTER_SHADOW_ALPHA,
            );
        }
    }

    pub fn draw_sparks(&self, tier: QualityTier, meshes: &meshes::Meshes) {
        let limit = if tier == QualityTier::Low {
            tuning::SPARK_LIMIT_LOW
        } else {
            tuning::SPARK_CAPACITY
        };
        for spark in self.sparks.iter().rev().take(limit) {
            meshes.draw_spark(
                spark.position,
                tuning::SPARK_RADIUS_BASE + spark.life * tuning::SPARK_RADIUS_LIFE_SCALE,
                spark.color,
                spark.life,
            );
        }
    }

    fn burst(&mut self, snapshot: &GameSnapshot) {
        let (x, z) = meshes::world_position(snapshot.player.position);
        let color = palette::for_stage(snapshot.run.stage, snapshot.run.wave).dew;
        for _ in 0..tuning::SPARK_BURST_COUNT {
            let angle = self.random();
            let speed = tuning::SPARK_SPEED_BASE + self.random() * tuning::SPARK_SPEED_VARIANCE;
            let rise = tuning::SPARK_RISE_BASE + self.random() * tuning::SPARK_RISE_VARIANCE;
            self.sparks.push(Spark {
                position: [x, tuning::SPARK_START_HEIGHT, z],
                velocity: [
                    (angle * core::f32::consts::TAU).cos() * speed,
                    rise,
                    (angle * core::f32::consts::TAU).sin() * speed,
                ],
                life: tuning::SPARK_INITIAL_LIFE,
                color,
            });
        }
    }

    fn mark_nearest_collected(&mut self, snapshot: &GameSnapshot) {
        let mut nearest = None;
        let mut distance = i64::MAX;
        for (index, position) in snapshot.objectives.light_positions.iter().enumerate() {
            let candidate = snapshot.player.position.distance_squared(*position);
            if !self.collected_lights[index] && candidate < distance {
                nearest = Some(index);
                distance = candidate;
            }
        }
        if let Some(index) = nearest {
            self.collected_lights[index] = true;
        }
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1_u32 << 24) as f32
    }
}
