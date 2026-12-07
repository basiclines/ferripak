use crate::gameplay::GameSnapshot;

#[derive(Clone, Copy)]
struct BeamShockwave {
    x_q8: i16,
    age: u8,
}

#[derive(Default)]
pub(crate) struct ImpactEffects {
    last_beam_ticks: u8,
    last_beam_x: i16,
    shockwave: Option<BeamShockwave>,
}

impl ImpactEffects {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn track(&mut self, snapshot: &GameSnapshot) {
        let ticks = snapshot.player.beam_ticks_remaining;
        if ticks > 0 {
            self.last_beam_ticks = ticks;
            self.last_beam_x = snapshot.player.beam_x_q8;
        } else if self.last_beam_ticks > 0 {
            self.shockwave = Some(BeamShockwave {
                x_q8: self.last_beam_x,
                age: 0,
            });
            self.last_beam_ticks = 0;
        }
    }

    pub fn shockwave_pass(&self) -> Option<([f32; 2], f32, f32)> {
        let shockwave = self.shockwave?;
        let progress = f32::from(shockwave.age) / 23.0;
        let x = f32::from(shockwave.x_q8) / 256.0 / 7.0;
        Some((
            [0.5 + x * 0.34, 0.48],
            0.05 + progress * 0.52,
            (1.0 - progress) * 0.018,
        ))
    }

    pub fn advance(&mut self) {
        if let Some(mut shockwave) = self.shockwave {
            if shockwave.age >= 23 {
                self.shockwave = None;
            } else {
                shockwave.age += 1;
                self.shockwave = Some(shockwave);
            }
        }
    }
}
