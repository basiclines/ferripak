use ferripak::audio::{self, Sound, Wave};

use crate::gameplay::{GameEvent, GameEventKind};

const MAX_CUES_PER_FRAME: usize = 2;
const MAX_QUEUED_CUES: usize = 24;
const MAX_TRACKED_VOICES: usize = 32;
const PEAK_GAIN_LIMIT: f32 = 0.8;
const FRAMES_PER_UPDATE: u32 = 800;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cue {
    sound: Sound,
    delay: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CueBatch {
    cues: [Option<Cue>; MAX_QUEUED_CUES],
    len: usize,
}

impl CueBatch {
    fn new() -> Self {
        Self {
            cues: [None; MAX_QUEUED_CUES],
            len: 0,
        }
    }

    fn push(&mut self, sound: Sound, delay: u8) {
        if self.len < self.cues.len() {
            self.cues[self.len] = Some(Cue { sound, delay });
            self.len += 1;
        }
    }
}

#[derive(Default)]
struct Planner {
    wall_cooldown: u8,
}

impl Planner {
    fn plan(&mut self, events: &[GameEvent], ui_changed: bool) -> CueBatch {
        let mut batch = CueBatch::new();
        if self.wall_cooldown > 0 {
            self.wall_cooldown -= 1;
        }
        for event in events {
            match event.kind {
                GameEventKind::Launch => {
                    batch.push(sine(260.0, 520.0, 0.12, 0.1), 0);
                }
                GameEventKind::PaddleHit => {
                    let moving_paddle = event.value > 1000;
                    let offset = if moving_paddle {
                        event.value.saturating_sub(1001)
                    } else {
                        event.value
                    };
                    let pitch = (330.0
                        + offset.min(1000) as f32 * 0.19
                        + if moving_paddle { 12.0 } else { 0.0 })
                    .min(520.0);
                    batch.push(sine(pitch, (pitch + 24.0).min(560.0), 0.055, 0.09), 0);
                    batch.push(noise(0.018, 0.035), 0);
                }
                GameEventKind::WallHit if self.wall_cooldown == 0 => {
                    batch.push(sine(180.0, 180.0, 0.025, 0.075), 0);
                    self.wall_cooldown = 3;
                }
                GameEventKind::WallHit => {}
                GameEventKind::BrickHit => {
                    let pitch = (440.0 + event.value.min(16) as f32 * 35.0).min(800.0);
                    batch.push(sine(pitch, pitch, 0.06, 0.09), 0);
                }
                GameEventKind::PrismHit => {
                    for (delay, pitch) in [(0, 523.0), (3, 659.0), (6, 784.0)] {
                        batch.push(sine(pitch, pitch, 0.075, 0.075), delay);
                    }
                }
                GameEventKind::OrbSplit => {
                    batch.push(sine(392.0, 784.0, 0.24, 0.08), 0);
                }
                GameEventKind::PulseCatch => {
                    batch.push(sine(180.0, 90.0, 0.12, 0.075), 0);
                }
                GameEventKind::PulseRelease => {
                    batch.push(sine(330.0, 660.0, 0.12, 0.08), 0);
                }
                GameEventKind::GuardianTelegraph => {
                    batch.push(sine(110.0, 110.0, 0.11, 0.08), 0);
                }
                GameEventKind::GuardianBreak => {
                    batch.push(sine(660.0, 880.0, 0.09, 0.085), 0);
                    batch.push(noise(0.025, 0.025), 0);
                }
                GameEventKind::Combo if event.value >= 4 && event.value % 4 == 0 => {
                    for (delay, pitch) in [(0, 660.0), (2, 784.0), (4, 988.0)] {
                        batch.push(sine(pitch, pitch, 0.07, 0.07), delay);
                    }
                }
                GameEventKind::Combo => {}
                GameEventKind::WaveCleared => {
                    for (delay, pitch) in [(0, 523.0), (3, 659.0), (6, 784.0), (9, 1047.0)] {
                        batch.push(sine(pitch, pitch, 0.09, 0.07), delay);
                    }
                }
                GameEventKind::StageCleared => {
                    batch.push(sine(130.0, 130.0, 0.18, 0.09), 0);
                }
                GameEventKind::LifeLost => {
                    batch.push(sine(260.0, 130.0, 0.2, 0.1), 0);
                }
                GameEventKind::GameOver => {
                    batch.push(sine(110.0, 110.0, 0.2, 0.09), 0);
                }
                GameEventKind::Paused | GameEventKind::Resumed | GameEventKind::Restarted => {
                    batch.push(sine(330.0, 330.0, 0.055, 0.06), 0);
                }
            }
        }
        if ui_changed {
            batch.push(sine(330.0, 660.0, 0.1, 0.08), 0);
        }
        batch
    }
}

#[derive(Clone, Copy, Default)]
struct VoiceBudget {
    volume: f32,
    frames_left: u32,
    total_frames: u32,
}

impl VoiceBudget {
    fn current_gain(self) -> f32 {
        if self.frames_left == 0 || self.total_frames == 0 {
            return 0.0;
        }
        let elapsed = self.total_frames - self.frames_left;
        let ratio = (0.001 / self.volume).powf(elapsed as f32 / self.total_frames as f32);
        self.volume * ratio
    }
}

pub struct FxAudio {
    planner: Planner,
    queued: [Option<Cue>; MAX_QUEUED_CUES],
    queued_len: usize,
    voices: [VoiceBudget; MAX_TRACKED_VOICES],
}

impl FxAudio {
    pub fn new() -> Self {
        Self {
            planner: Planner::default(),
            queued: [None; MAX_QUEUED_CUES],
            queued_len: 0,
            voices: [VoiceBudget::default(); MAX_TRACKED_VOICES],
        }
    }

    pub fn dispatch(&mut self, events: &[GameEvent], ui_changed: bool) {
        self.advance_voice_budget();
        let batch = self.planner.plan(events, ui_changed);
        for cue in batch.cues.into_iter().flatten() {
            self.enqueue(cue);
        }
        self.play_ready();
    }

    fn enqueue(&mut self, cue: Cue) {
        if self.queued_len < self.queued.len() {
            self.queued[self.queued_len] = Some(cue);
            self.queued_len += 1;
        }
    }

    fn advance_voice_budget(&mut self) {
        for voice in &mut self.voices {
            voice.frames_left = voice.frames_left.saturating_sub(FRAMES_PER_UPDATE);
            if voice.frames_left == 0 {
                *voice = VoiceBudget::default();
            }
        }
    }

    fn play_ready(&mut self) {
        let mut played = 0;
        let mut index = 0;
        while index < self.queued_len && played < MAX_CUES_PER_FRAME {
            let Some(mut cue) = self.queued[index] else {
                self.remove(index);
                continue;
            };
            if cue.delay > 0 {
                cue.delay -= 1;
                self.queued[index] = Some(cue);
                index += 1;
                continue;
            }
            if !self.reserve_voice(cue.sound) {
                index += 1;
                continue;
            }
            audio::play(cue.sound);
            self.remove(index);
            played += 1;
        }
    }

    fn reserve_voice(&mut self, sound: Sound) -> bool {
        let Some(slot) = self.voices.iter().position(|voice| voice.frames_left == 0) else {
            return false;
        };
        let gain: f32 = self.voices.iter().map(|voice| voice.current_gain()).sum();
        if gain + sound.volume > PEAK_GAIN_LIMIT {
            return false;
        }
        let frames = (sound.seconds * audio::SAMPLE_RATE as f32) as u32;
        self.voices[slot] = VoiceBudget {
            volume: sound.volume,
            frames_left: frames,
            total_frames: frames,
        };
        true
    }

    fn remove(&mut self, index: usize) {
        self.queued.copy_within(index + 1..self.queued_len, index);
        self.queued_len -= 1;
        self.queued[self.queued_len] = None;
    }
}

fn sine(from_hz: f32, to_hz: f32, seconds: f32, volume: f32) -> Sound {
    Sound {
        wave: Wave::Sine,
        from_hz,
        to_hz,
        seconds,
        volume,
    }
}

fn noise(seconds: f32, volume: f32) -> Sound {
    Sound {
        wave: Wave::Noise,
        from_hz: 0.0,
        to_hz: 0.0,
        seconds,
        volume,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: GameEventKind, value: u32) -> GameEvent {
        GameEvent {
            kind,
            value,
            ..GameEvent::default()
        }
    }

    #[test]
    fn every_gameplay_event_maps_to_bounded_valid_sounds() {
        let kinds = [
            GameEventKind::Launch,
            GameEventKind::PaddleHit,
            GameEventKind::WallHit,
            GameEventKind::BrickHit,
            GameEventKind::PrismHit,
            GameEventKind::OrbSplit,
            GameEventKind::PulseCatch,
            GameEventKind::PulseRelease,
            GameEventKind::LifeLost,
            GameEventKind::WaveCleared,
            GameEventKind::StageCleared,
            GameEventKind::GuardianTelegraph,
            GameEventKind::GuardianBreak,
            GameEventKind::Combo,
            GameEventKind::Paused,
            GameEventKind::Resumed,
            GameEventKind::GameOver,
            GameEventKind::Restarted,
        ];
        let mut planner = Planner::default();
        for kind in kinds {
            let batch = planner.plan(&[event(kind, 4)], false);
            assert!(batch.len <= 4, "{kind:?} exceeded its per-event cue bound");
            for cue in batch.cues.into_iter().flatten() {
                assert!(cue.sound.volume > 0.0 && cue.sound.volume <= 0.1);
                assert!(cue.sound.seconds > 0.0 && cue.sound.seconds <= 0.24);
                assert!(cue.sound.from_hz >= 0.0 && cue.sound.to_hz >= 0.0);
                assert!(cue.delay <= 9);
            }
        }
    }

    #[test]
    fn combo_pitch_caps_and_wall_ticks_are_throttled() {
        let mut planner = Planner::default();
        let high_combo = planner.plan(&[event(GameEventKind::BrickHit, u32::MAX)], false);
        assert_eq!(high_combo.cues[0].unwrap().sound.from_hz, 800.0);

        assert_eq!(
            planner.plan(&[event(GameEventKind::WallHit, 0)], false).len,
            1
        );
        assert_eq!(
            planner.plan(&[event(GameEventKind::WallHit, 0)], false).len,
            0
        );
        assert_eq!(
            planner.plan(&[event(GameEventKind::WallHit, 0)], false).len,
            0
        );
        assert_eq!(
            planner.plan(&[event(GameEventKind::WallHit, 0)], false).len,
            1
        );
    }

    #[test]
    fn paddle_english_adds_pitch_without_exceeding_the_cap() {
        let mut planner = Planner::default();
        let centered = planner.plan(&[event(GameEventKind::PaddleHit, 0)], false);
        let english = planner.plan(&[event(GameEventKind::PaddleHit, 1001)], false);
        let edge_english = planner.plan(&[event(GameEventKind::PaddleHit, 2001)], false);
        assert!(english.cues[0].unwrap().sound.from_hz > centered.cues[0].unwrap().sound.from_hz);
        assert_eq!(edge_english.cues[0].unwrap().sound.from_hz, 520.0);
    }

    #[test]
    fn overlapping_voice_budget_never_exceeds_peak_limit() {
        let mut fx = FxAudio::new();
        let sound = sine(440.0, 440.0, 0.24, 0.08);
        for _ in 0..9 {
            assert!(fx.reserve_voice(sound));
        }
        assert!(fx.reserve_voice(sound));
        assert!(!fx.reserve_voice(sound));
        let sum: f32 = fx.voices.iter().map(|voice| voice.current_gain()).sum();
        assert!(sum <= PEAK_GAIN_LIMIT);
    }
}
