//! Sound: a small synth that plays tones and noise. [`play`] starts a sound, and after every
//! update the SDK mixes what's playing and sends RetroArch 1/60 s of 16-bit stereo at 48 kHz.

use std::f32::consts::TAU;

use crate::sys;

pub const SAMPLE_RATE: u32 = 48_000;
/// Stereo frames sent after each update.
pub const FRAMES_PER_UPDATE: usize = SAMPLE_RATE as usize / 60;
const MAX_VOICES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    /// White noise. It ignores the pitch.
    Noise,
}

/// A sound that glides from one pitch to another and fades out, like a Web Audio oscillator
/// with exponential ramps on its frequency and gain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub wave: Wave,
    pub from_hz: f32,
    pub to_hz: f32,
    pub seconds: f32,
    /// Starting loudness, 0 to 1. It fades to 0.001 by the end.
    pub volume: f32,
}

/// Starts a sound. Sounds play on top of each other, up to 32 simultaneous voices.
/// Additional sounds are ignored while all voices are active.
pub fn play(sound: Sound) {
    unsafe { (*(&raw mut SYNTH)).play(sound) };
}

/// Mixes the next 1/60 s and sends it to RetroArch, silence included. The [`game!`](crate::game)
/// macro calls this after every update.
#[doc(hidden)]
pub fn flush() {
    let mut samples = [0; FRAMES_PER_UPDATE * 2];
    unsafe {
        (*(&raw mut SYNTH)).mix(&mut samples);
        sys::audio(samples.as_ptr(), size_of_val(&samples));
    }
}

// The core calls one export at a time, so nothing else touches the synth.
static mut SYNTH: Synth = Synth {
    voices: [None; MAX_VOICES],
    noise: 0x2545_f491,
};

#[derive(Clone, Copy)]
struct Voice {
    wave: Wave,
    /// Position in the current wave cycle, 0 to 1.
    phase: f32,
    hz: f32,
    hz_step: f32,
    gain: f32,
    gain_step: f32,
    frames_left: u32,
}

struct Synth {
    voices: [Option<Voice>; MAX_VOICES],
    /// Xorshift state for noise.
    noise: u32,
}

impl Synth {
    fn play(&mut self, sound: Sound) {
        let frames = (sound.seconds * SAMPLE_RATE as f32) as u32;
        if frames == 0 || sound.volume <= 0.0 {
            return;
        }
        // Each frame multiplies pitch and gain by a constant, which makes the ramps exponential.
        let per_frame = |ratio: f32| {
            if ratio > 0.0 {
                ratio.powf(1.0 / frames as f32)
            } else {
                1.0
            }
        };
        let Some(slot) = self.voices.iter_mut().find(|slot| slot.is_none()) else {
            return;
        };
        *slot = Some(Voice {
            wave: sound.wave,
            phase: 0.0,
            hz: sound.from_hz,
            hz_step: per_frame(sound.to_hz / sound.from_hz),
            gain: sound.volume,
            gain_step: per_frame(0.001 / sound.volume),
            frames_left: frames,
        });
    }

    /// Writes interleaved left and right samples into `out`, which starts silent.
    fn mix(&mut self, out: &mut [i16]) {
        // Most updates are silent. Skipping the loop keeps them cheap in the interpreter.
        if self.voices.iter().all(Option::is_none) {
            return;
        }
        for frame in out.chunks_exact_mut(2) {
            let mut sample = 0.0;
            for slot in &mut self.voices {
                let Some(voice) = slot.as_mut() else {
                    continue;
                };
                let wave = match voice.wave {
                    Wave::Sine => (voice.phase * TAU).sin(),
                    Wave::Noise => {
                        self.noise ^= self.noise << 13;
                        self.noise ^= self.noise >> 17;
                        self.noise ^= self.noise << 5;
                        self.noise as i32 as f32 / i32::MAX as f32
                    }
                };
                sample += voice.gain * wave;
                voice.phase = (voice.phase + voice.hz / SAMPLE_RATE as f32).fract();
                voice.hz *= voice.hz_step;
                voice.gain *= voice.gain_step;
                voice.frames_left -= 1;
                if voice.frames_left == 0 {
                    *slot = None;
                }
            }
            // Float to integer casts saturate, so loud mixes clip instead of wrapping.
            frame.fill((sample * i16::MAX as f32) as i16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(sound: Sound, frames: usize) -> Vec<i16> {
        let mut synth = Synth {
            voices: [None; MAX_VOICES],
            noise: 1,
        };
        synth.play(sound);
        let mut out = vec![0; frames * 2];
        synth.mix(&mut out);
        out.chunks_exact(2).map(|frame| frame[0]).collect()
    }

    fn peak(samples: &[i16]) -> i16 {
        samples
            .iter()
            .map(|sample| sample.saturating_abs())
            .max()
            .unwrap()
    }

    fn crossings(samples: &[i16]) -> usize {
        samples
            .windows(2)
            .filter(|pair| (pair[0] < 0) != (pair[1] < 0))
            .count()
    }

    #[test]
    fn a_tone_starts_at_its_volume_fades_out_then_stops() {
        let tone = Sound {
            wave: Wave::Sine,
            from_hz: 440.0,
            to_hz: 440.0,
            seconds: 0.1,
            volume: 0.5,
        };
        let samples = render(tone, 6000);
        assert!(
            (15500..=16384).contains(&peak(&samples[..200])),
            "starts near half volume"
        );
        assert!(peak(&samples[4700..4800]) < 100, "fades to almost nothing");
        assert_eq!(peak(&samples[4800..]), 0, "silent after 0.1 s");
    }

    #[test]
    fn a_tone_glides_between_pitches() {
        let glide = Sound {
            wave: Wave::Sine,
            from_hz: 1000.0,
            to_hz: 2000.0,
            seconds: 1.0,
            volume: 1.0,
        };
        let samples = render(glide, 48_000);
        // A sine crosses zero twice per cycle: about 207 times in the first 0.1 s, 387 in the last.
        assert!((195..220).contains(&crossings(&samples[..4800])));
        assert!((375..400).contains(&crossings(&samples[43_200..])));
    }

    #[test]
    fn noise_is_loud_and_irregular() {
        let noise = Sound {
            wave: Wave::Noise,
            from_hz: 0.0,
            to_hz: 0.0,
            seconds: 0.1,
            volume: 1.0,
        };
        let samples = render(noise, 480);
        assert!(peak(&samples) > 20000);
        assert!(
            crossings(&samples) > 100,
            "a 440 Hz tone would cross 8 times here"
        );
    }

    #[test]
    fn voice_storage_is_bounded_and_rejects_sounds_when_full() {
        let sound = Sound {
            wave: Wave::Sine,
            from_hz: 440.0,
            to_hz: 440.0,
            seconds: 1.0,
            volume: 0.5,
        };
        let mut synth = Synth {
            voices: [None; MAX_VOICES],
            noise: 1,
        };
        for _ in 0..MAX_VOICES {
            synth.play(sound);
        }
        synth.play(sound);
        assert_eq!(synth.voices.iter().flatten().count(), MAX_VOICES);
    }

    #[test]
    fn expired_voice_slots_are_reused() {
        let sound = Sound {
            wave: Wave::Sine,
            from_hz: 440.0,
            to_hz: 440.0,
            seconds: 2.0 / SAMPLE_RATE as f32,
            volume: 0.5,
        };
        let mut synth = Synth {
            voices: [None; MAX_VOICES],
            noise: 1,
        };
        synth.play(sound);
        let mut out = [0; 4];
        synth.mix(&mut out);
        assert!(synth.voices.iter().all(Option::is_none));
        synth.play(sound);
        assert_eq!(synth.voices.iter().flatten().count(), 1);
    }
}
