use crate::gameplay::entities::GameEvent;

pub const MAX_CUES_PER_FRAME: usize = 8;
const MAX_ACTIVE_VOICES: usize = 8;
const MOVE_COOLDOWN: u8 = 4;
const MAX_PEAK_GAIN: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundCue {
    pub wave: ferripak::audio::Wave,
    pub from_hz: f32,
    pub to_hz: f32,
    pub seconds: f32,
    pub volume: f32,
}

impl SoundCue {
    const fn sine(from_hz: f32, to_hz: f32, seconds: f32, volume: f32) -> Self {
        Self {
            wave: ferripak::audio::Wave::Sine,
            from_hz,
            to_hz,
            seconds,
            volume,
        }
    }

    const fn noise(seconds: f32, volume: f32) -> Self {
        Self {
            wave: ferripak::audio::Wave::Noise,
            from_hz: 0.0,
            to_hz: 0.0,
            seconds,
            volume,
        }
    }

    pub(crate) fn play(self) {
        ferripak::audio::play(ferripak::audio::Sound {
            wave: self.wave,
            from_hz: self.from_hz,
            to_hz: self.to_hz,
            seconds: self.seconds,
            volume: self.volume,
        });
    }

    fn lifetime_frames(self) -> u8 {
        (self.seconds * 60.0).ceil().clamp(1.0, u8::MAX as f32) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CueBatch {
    cues: [Option<SoundCue>; MAX_CUES_PER_FRAME],
    len: usize,
}

impl CueBatch {
    const fn new() -> Self {
        Self {
            cues: [None; MAX_CUES_PER_FRAME],
            len: 0,
        }
    }

    fn push(&mut self, cue: SoundCue) {
        if self.len < self.cues.len() {
            self.cues[self.len] = Some(cue);
            self.len += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = SoundCue> + '_ {
        self.cues[..self.len].iter().flatten().copied()
    }
}

pub fn cues_for_events(events: u16, combo: u16) -> CueBatch {
    let mut cues = CueBatch::new();
    add_event(&mut cues, events, GameEvent::GameOver, combo);
    add_event(&mut cues, events, GameEvent::StageAdvanced, combo);
    add_event(&mut cues, events, GameEvent::Shockwave, combo);
    add_event(&mut cues, events, GameEvent::LayerCleared, combo);
    add_event(&mut cues, events, GameEvent::Cascade, combo);
    add_event(&mut cues, events, GameEvent::GravityChanged, combo);
    add_event(&mut cues, events, GameEvent::HardDrop, combo);
    add_event(&mut cues, events, GameEvent::Locked, combo);
    add_event(&mut cues, events, GameEvent::Held, combo);
    add_event(&mut cues, events, GameEvent::ShardRotated, combo);
    add_event(&mut cues, events, GameEvent::Moved, combo);
    cues
}

fn add_event(batch: &mut CueBatch, events: u16, event: GameEvent, combo: u16) {
    if events & event.flag() == 0 {
        return;
    }
    match event {
        GameEvent::Moved => batch.push(SoundCue::sine(150.0, 190.0, 0.035, 0.08)),
        GameEvent::ShardRotated => batch.push(SoundCue::sine(280.0, 420.0, 0.055, 0.13)),
        GameEvent::Held => {
            batch.push(SoundCue::sine(330.0, 440.0, 0.085, 0.12));
            batch.push(SoundCue::noise(0.022, 0.035));
        }
        GameEvent::GravityChanged => batch.push(SoundCue::sine(190.0, 470.0, 0.24, 0.16)),
        GameEvent::Shockwave => {
            batch.push(SoundCue::sine(70.0, 720.0, 0.34, 0.24));
            batch.push(SoundCue::noise(0.05, 0.12));
        }
        GameEvent::HardDrop => {
            batch.push(SoundCue::sine(180.0, 58.0, 0.09, 0.28));
            batch.push(SoundCue::noise(0.032, 0.15));
        }
        GameEvent::Locked => {
            batch.push(SoundCue::sine(110.0, 82.0, 0.05, 0.15));
            batch.push(SoundCue::noise(0.018, 0.06));
        }
        GameEvent::LayerCleared => {
            let escalation = combo.min(8) as f32 * 22.0;
            batch.push(SoundCue::sine(
                440.0 + escalation,
                520.0 + escalation,
                0.22,
                0.16,
            ));
            batch.push(SoundCue::sine(
                550.0 + escalation,
                660.0 + escalation,
                0.24,
                0.12,
            ));
            batch.push(SoundCue::sine(
                660.0 + escalation,
                880.0 + escalation,
                0.26,
                0.09,
            ));
        }
        GameEvent::Cascade => batch.push(SoundCue::sine(520.0, 280.0, 0.14, 0.12)),
        GameEvent::StageAdvanced => batch.push(SoundCue::sine(440.0, 554.0, 0.16, 0.15)),
        GameEvent::GameOver => batch.push(SoundCue::sine(330.0, 220.0, 0.18, 0.16)),
        GameEvent::Paused => {}
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stinger {
    #[default]
    None,
    Stage {
        next: u8,
        wait: u8,
    },
    GameOver {
        next: u8,
        wait: u8,
    },
}

impl Stinger {
    fn start(&mut self, events: u16) {
        if events & GameEvent::GameOver.flag() != 0 {
            *self = Self::GameOver { next: 1, wait: 5 };
        } else if events & GameEvent::StageAdvanced.flag() != 0 {
            *self = Self::Stage { next: 1, wait: 5 };
        }
    }

    fn next_cue(&mut self) -> Option<SoundCue> {
        match self {
            Self::None => None,
            Self::Stage { next, wait } => {
                if *wait > 0 {
                    *wait -= 1;
                    return None;
                }
                let notes = [554.0, 659.0, 784.0, 988.0];
                let Some(frequency) = notes.get(*next as usize - 1).copied() else {
                    *self = Self::None;
                    return None;
                };
                *next += 1;
                *wait = 5;
                Some(SoundCue::sine(frequency, frequency * 1.12, 0.16, 0.12))
            }
            Self::GameOver { next, wait } => {
                if *wait > 0 {
                    *wait -= 1;
                    return None;
                }
                let notes = [220.0, 165.0];
                let Some(frequency) = notes.get(*next as usize - 1).copied() else {
                    *self = Self::None;
                    return None;
                };
                *next += 1;
                *wait = 6;
                Some(SoundCue::sine(frequency, frequency * 0.82, 0.2, 0.13))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Synthesizer {
    voices: [Voice; MAX_ACTIVE_VOICES],
    move_cooldown: u8,
    stinger: Stinger,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    frames: u8,
    gain: f32,
}

impl Synthesizer {
    pub fn update(&mut self, events: u16, combo: u16, paused: bool) -> CueBatch {
        self.age_voices();
        self.move_cooldown = self.move_cooldown.saturating_sub(1);
        if paused {
            return CueBatch::new();
        }

        let move_event = events & GameEvent::Moved.flag() != 0;
        let events = if move_event && self.move_cooldown > 0 {
            events & !GameEvent::Moved.flag()
        } else {
            if move_event {
                self.move_cooldown = MOVE_COOLDOWN;
            }
            events
        };
        let batch = cues_for_events(events, combo);
        let mut scheduled = CueBatch::new();
        self.stinger.start(events);
        for cue in batch.iter() {
            self.schedule(cue, &mut scheduled);
        }
        if events & (GameEvent::StageAdvanced.flag() | GameEvent::GameOver.flag()) == 0
            && let Some(cue) = self.stinger.next_cue()
        {
            self.schedule(cue, &mut scheduled);
        }
        scheduled
    }

    fn age_voices(&mut self) {
        for voice in &mut self.voices {
            voice.frames = voice.frames.saturating_sub(1);
            if voice.frames == 0 {
                voice.gain = 0.0;
            }
        }
    }

    fn schedule(&mut self, cue: SoundCue, scheduled: &mut CueBatch) {
        if self.active_peak_gain() + cue.volume > MAX_PEAK_GAIN {
            return;
        }
        let Some(slot) = self.voices.iter_mut().find(|voice| voice.frames == 0) else {
            return;
        };
        *slot = Voice {
            frames: cue.lifetime_frames(),
            gain: cue.volume,
        };
        scheduled.push(cue);
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|voice| voice.frames > 0).count()
    }

    pub fn active_peak_gain(&self) -> f32 {
        self.voices.iter().map(|voice| voice.gain).sum()
    }

    pub fn movement_cooldown(&self) -> u8 {
        self.move_cooldown
    }
}
