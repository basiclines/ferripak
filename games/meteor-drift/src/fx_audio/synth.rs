use ferripak::audio::{Sound, Wave};

use crate::gameplay::{GameEvent, GameMode, GameSnapshot};

const MAX_ACTIVE_VOICES: usize = 8;
const MAX_NEW_VOICES_PER_TICK: usize = 2;
const THRUST_COOLDOWN_TICKS: u8 = 4;
const WARNING_COOLDOWN_TICKS: u8 = 60;
const CLEAR_NOTES: [f32; 4] = [440.0, 554.0, 659.0, 880.0];
const COMBO_NOTES: [f32; 3] = [523.0, 659.0, 784.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Menu,
    Thrust,
    Pulse,
    Impact,
    Core,
    Burst,
    Warning,
    Clear,
    Loss,
    Quality,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioPlan {
    pub sounds: [Option<Sound>; MAX_NEW_VOICES_PER_TICK],
    pub len: usize,
    pub active_voices: usize,
}

impl AudioPlan {
    fn new(active_voices: usize) -> Self {
        Self {
            sounds: [None; MAX_NEW_VOICES_PER_TICK],
            len: 0,
            active_voices,
        }
    }

    fn push(&mut self, sound: Sound, voices: &mut [u8; MAX_ACTIVE_VOICES]) -> bool {
        if self.len == MAX_NEW_VOICES_PER_TICK || self.active_voices == MAX_ACTIVE_VOICES {
            return false;
        }
        let Some(slot) = voices.iter_mut().find(|frames| **frames == 0) else {
            return false;
        };
        *slot = (sound.seconds * 60.0).ceil().max(1.0) as u8;
        self.sounds[self.len] = Some(sound);
        self.len += 1;
        self.active_voices += 1;
        true
    }
}

#[derive(Clone, Debug, Default)]
pub struct FxAudio {
    voices: [u8; MAX_ACTIVE_VOICES],
    thrust_cooldown: u8,
    warning_cooldown: u8,
    last_combo: u16,
    clear_step: Option<usize>,
    combo_step: Option<usize>,
    game_over_note_pending: bool,
}

impl FxAudio {
    pub fn update(&mut self, snapshot: &GameSnapshot) -> AudioPlan {
        self.advance_voices();
        self.thrust_cooldown = self.thrust_cooldown.saturating_sub(1);
        self.warning_cooldown = self.warning_cooldown.saturating_sub(1);
        let mut plan = AudioPlan::new(self.active_voice_count());
        let had_game_over_note = self.game_over_note_pending;
        self.game_over_note_pending = false;
        let hit = snapshot
            .events
            .iter()
            .any(|event| *event == GameEvent::MeteorHit);
        if hit && snapshot.combo >= 4 && self.last_combo < 4 {
            self.combo_step = Some(0);
        }
        self.last_combo = snapshot.combo;
        if snapshot
            .events
            .iter()
            .any(|event| *event == GameEvent::WaveClear)
        {
            self.clear_step = Some(0);
        }

        if let Some(step) = self.combo_step {
            if plan.push(note(COMBO_NOTES[step], 0.055, 0.07), &mut self.voices) {
                self.combo_step = (step + 1 < COMBO_NOTES.len()).then_some(step + 1);
            }
        } else if let Some(step) = self.clear_step {
            if plan.push(note(CLEAR_NOTES[step], 0.06, 0.07), &mut self.voices) {
                self.clear_step = (step + 1 < CLEAR_NOTES.len()).then_some(step + 1);
            }
        }

        for event in snapshot.events.iter().copied() {
            let cue = cue_for(event);
            if cue == Cue::Clear {
                continue;
            }
            if cue == Cue::Thrust {
                if self.thrust_cooldown > 0 {
                    continue;
                }
                self.thrust_cooldown = THRUST_COOLDOWN_TICKS;
            }
            if cue == Cue::Warning {
                if self.warning_cooldown > 0 {
                    continue;
                }
                self.warning_cooldown = WARNING_COOLDOWN_TICKS;
            }
            for sound in cue_sounds(cue, snapshot.mode).into_iter().flatten() {
                plan.push(sound, &mut self.voices);
            }
            if cue == Cue::Loss && snapshot.mode == GameMode::GameOver {
                self.game_over_note_pending = true;
            }
        }

        if had_game_over_note {
            let newly_pending = self.game_over_note_pending;
            self.game_over_note_pending =
                !plan.push(note(110.0, 0.08, 0.04), &mut self.voices) || newly_pending;
        }

        #[cfg(target_arch = "wasm32")]
        for sound in plan.sounds.iter().flatten() {
            ferripak::audio::play(*sound);
        }

        plan
    }

    fn advance_voices(&mut self) {
        for frames in &mut self.voices {
            *frames = frames.saturating_sub(1);
        }
    }

    fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|frames| **frames > 0).count()
    }
}

pub fn cue_for(event: GameEvent) -> Cue {
    match event {
        GameEvent::Menu => Cue::Menu,
        GameEvent::Thrust => Cue::Thrust,
        GameEvent::PulseFired => Cue::Pulse,
        GameEvent::MeteorHit => Cue::Impact,
        GameEvent::CoreReveal => Cue::Core,
        GameEvent::GravityBurst => Cue::Burst,
        GameEvent::BoundaryWarning => Cue::Warning,
        GameEvent::WaveClear => Cue::Clear,
        GameEvent::ShipLoss => Cue::Loss,
        GameEvent::QualityChanged => Cue::Quality,
    }
}

fn cue_sounds(cue: Cue, mode: GameMode) -> [Option<Sound>; 2] {
    match cue {
        Cue::Menu if mode == GameMode::Paused => [Some(sweep(440.0, 330.0, 0.06, 0.07)), None],
        Cue::Menu => [Some(sweep(330.0, 440.0, 0.06, 0.07)), None],
        Cue::Thrust => [Some(sweep(72.0, 96.0, 0.04, 0.025)), None],
        Cue::Pulse => [Some(sweep(520.0, 780.0, 0.035, 0.05)), None],
        Cue::Impact => [Some(noise(0.035, 0.06)), Some(note(220.0, 0.035, 0.035))],
        Cue::Core => [Some(sweep(260.0, 1040.0, 0.16, 0.08)), None],
        Cue::Burst => [
            Some(sweep(180.0, 720.0, 0.14, 0.09)),
            Some(noise(0.04, 0.025)),
        ],
        Cue::Warning => [Some(note(110.0, 0.08, 0.05)), None],
        Cue::Clear => [None, None],
        Cue::Loss => [Some(sweep(300.0, 80.0, 0.18, 0.10)), None],
        Cue::Quality => [Some(sweep(440.0, 660.0, 0.06, 0.05)), None],
    }
}

fn note(hz: f32, seconds: f32, volume: f32) -> Sound {
    sweep(hz, hz, seconds, volume)
}

fn sweep(from_hz: f32, to_hz: f32, seconds: f32, volume: f32) -> Sound {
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
