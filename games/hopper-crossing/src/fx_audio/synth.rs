use crate::gameplay::{GameEvent, GameEventKind};

const MAX_SOUNDS_PER_UPDATE: usize = 2;
const MAX_TRACKED_VOICES: usize = 8;
const MAX_CUE_MS: u16 = 240;
const MAX_CUE_VOLUME: f32 = 0.10;
const PEAK_GAIN_BUDGET: f32 = 0.65;
const FRAMES_PER_UPDATE: u32 = 800;
const NEAR_MISS_COOLDOWN: u32 = 8;
const TELEGRAPH_COOLDOWN: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Noise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub event: GameEventKind,
    pub wave: Wave,
    pub from_hz: u16,
    pub to_hz: u16,
    pub duration_ms: u16,
    pub volume: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CueBatch {
    cues: [Option<Cue>; MAX_SOUNDS_PER_UPDATE],
    len: usize,
}

impl CueBatch {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = Cue> + '_ {
        self.cues[..self.len].iter().flatten().copied()
    }

    fn push(&mut self, cue: Cue) {
        if self.len < MAX_SOUNDS_PER_UPDATE {
            self.cues[self.len] = Some(cue);
            self.len += 1;
        }
    }
}

fn cue(
    event: GameEventKind,
    wave: Wave,
    from_hz: u16,
    to_hz: u16,
    duration_ms: u16,
    volume: f32,
) -> Cue {
    Cue {
        event,
        wave,
        from_hz,
        to_hz,
        duration_ms: duration_ms.min(MAX_CUE_MS),
        volume: volume.clamp(0.0, MAX_CUE_VOLUME),
    }
}

fn event_cues(event: GameEvent) -> [Option<Cue>; 2] {
    use GameEventKind as Kind;
    let kind = event.kind;
    match kind {
        Kind::Hop => [Some(cue(kind, Wave::Sine, 180, 360, 70, 0.07)), None],
        Kind::NearMiss => [Some(cue(kind, Wave::Sine, 660, 660, 45, 0.06)), None],
        Kind::Spark => [Some(cue(kind, Wave::Sine, 520, 780, 120, 0.08)), None],
        Kind::Collision => [
            Some(cue(kind, Wave::Sine, 130, 65, 200, 0.065)),
            Some(cue(kind, Wave::Noise, 0, 0, 25, 0.035)),
        ],
        Kind::LifeLost => [Some(cue(kind, Wave::Sine, 130, 65, 200, 0.08)), None],
        Kind::Paused | Kind::Resumed | Kind::AttractFinished => {
            [Some(cue(kind, Wave::Sine, 330, 330, 60, 0.05)), None]
        }
        Kind::Delivery | Kind::StageClear => {
            [Some(cue(kind, Wave::Sine, 523, 523, 80, 0.065)), None]
        }
        Kind::GameOver => [Some(cue(kind, Wave::Sine, 330, 110, 180, 0.08)), None],
        Kind::StageStart => [Some(cue(kind, Wave::Sine, 440, 660, 100, 0.06)), None],
        Kind::SubmergeTelegraph => [Some(cue(kind, Wave::Sine, 110, 110, 140, 0.07)), None],
        Kind::SurgeStart => [Some(cue(kind, Wave::Sine, 95, 95, 180, 0.08)), None],
        Kind::Rewind => [Some(cue(kind, Wave::Sine, 880, 220, 180, 0.09)), None],
        Kind::Respawn | Kind::DeliveryAttempt => [None, None],
    }
}

pub fn cues(events: &[GameEvent]) -> CueBatch {
    let mut batch = CueBatch::default();
    for event in events {
        for cue in event_cues(*event).into_iter().flatten() {
            batch.push(cue);
        }
    }
    batch
}

#[derive(Clone, Copy, Debug, Default)]
struct TrackedVoice {
    frames_left: u32,
    gain: f32,
}

#[derive(Clone, Copy, Debug)]
struct Stinger {
    event: GameEventKind,
    notes: [u16; 3],
    next_note: usize,
    due_update: u64,
}

#[derive(Debug, Default)]
pub struct FxAudio {
    voices: [TrackedVoice; MAX_TRACKED_VOICES],
    last_near_miss: Option<u32>,
    last_telegraph: Option<u32>,
    update: u64,
    stinger: Option<Stinger>,
}

impl FxAudio {
    pub fn active_voices(&self) -> usize {
        self.voices
            .iter()
            .filter(|voice| voice.frames_left > 0)
            .count()
    }

    pub fn tracked_gain(&self) -> f32 {
        self.voices.iter().map(|voice| voice.gain).sum()
    }

    pub fn schedule(&mut self, events: &[GameEvent], quality_changed: bool) -> CueBatch {
        self.update = self.update.wrapping_add(1);
        self.advance_voices();
        self.start_stinger(events);

        let mut batch = CueBatch::default();
        if let Some(stinger_cue) = self.stinger_cue() {
            self.admit(stinger_cue, &mut batch);
        }

        for event in events {
            if is_stinger_event(event.kind) || !self.cooldown_ready(*event) {
                continue;
            }
            for candidate in event_cues(*event).into_iter().flatten() {
                self.admit(candidate, &mut batch);
            }
        }

        if quality_changed && batch.len() < MAX_SOUNDS_PER_UPDATE {
            self.admit(
                cue(GameEventKind::StageStart, Wave::Sine, 330, 330, 60, 0.04),
                &mut batch,
            );
        }
        batch
    }

    pub fn update(&mut self, events: &[GameEvent], quality_changed: bool) {
        let batch = self.schedule(events, quality_changed);
        #[cfg(target_arch = "wasm32")]
        for cue in batch.iter() {
            ferripak::audio::play(ferripak::audio::Sound {
                wave: match cue.wave {
                    Wave::Sine => ferripak::audio::Wave::Sine,
                    Wave::Noise => ferripak::audio::Wave::Noise,
                },
                from_hz: f32::from(cue.from_hz),
                to_hz: f32::from(cue.to_hz),
                seconds: f32::from(cue.duration_ms) / 1000.0,
                volume: cue.volume,
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = batch;
    }

    fn advance_voices(&mut self) {
        for voice in &mut self.voices {
            voice.frames_left = voice.frames_left.saturating_sub(FRAMES_PER_UPDATE);
            if voice.frames_left == 0 {
                *voice = TrackedVoice::default();
            }
        }
    }

    fn start_stinger(&mut self, events: &[GameEvent]) {
        let game_over = events
            .iter()
            .any(|event| event.kind == GameEventKind::GameOver);
        let delivered = events.iter().any(|event| {
            matches!(
                event.kind,
                GameEventKind::Delivery | GameEventKind::StageClear
            )
        });
        if game_over {
            self.stinger = Some(Stinger {
                event: GameEventKind::GameOver,
                notes: [330, 220, 110],
                next_note: 0,
                due_update: self.update,
            });
        } else if delivered {
            self.stinger = Some(Stinger {
                event: GameEventKind::StageClear,
                notes: [523, 659, 784],
                next_note: 0,
                due_update: self.update,
            });
        }
    }

    fn stinger_cue(&mut self) -> Option<Cue> {
        let stinger = self.stinger.as_mut()?;
        if self.update < stinger.due_update {
            return None;
        }
        let frequency = stinger.notes[stinger.next_note];
        let cue = cue(stinger.event, Wave::Sine, frequency, frequency, 80, 0.065);
        stinger.next_note += 1;
        if stinger.next_note == stinger.notes.len() {
            self.stinger = None;
        } else {
            stinger.due_update = self.update + 3;
        }
        Some(cue)
    }

    fn cooldown_ready(&mut self, event: GameEvent) -> bool {
        match event.kind {
            GameEventKind::NearMiss => {
                cooldown(&mut self.last_near_miss, event.tick, NEAR_MISS_COOLDOWN)
            }
            GameEventKind::SubmergeTelegraph => {
                cooldown(&mut self.last_telegraph, event.tick, TELEGRAPH_COOLDOWN)
            }
            _ => true,
        }
    }

    fn admit(&mut self, mut cue: Cue, batch: &mut CueBatch) {
        if batch.len() == MAX_SOUNDS_PER_UPDATE {
            return;
        }
        let Some(index) = self.voices.iter().position(|voice| voice.frames_left == 0) else {
            return;
        };
        let used_gain = self.voices.iter().map(|voice| voice.gain).sum::<f32>();
        cue.volume = cue.volume.min((PEAK_GAIN_BUDGET - used_gain).max(0.0));
        if cue.volume <= 0.0 {
            return;
        }
        self.voices[index] = TrackedVoice {
            frames_left: u32::from(cue.duration_ms) * 48,
            gain: cue.volume,
        };
        batch.push(cue);
    }
}

fn is_stinger_event(kind: GameEventKind) -> bool {
    matches!(
        kind,
        GameEventKind::Delivery | GameEventKind::StageClear | GameEventKind::GameOver
    )
}

fn cooldown(last: &mut Option<u32>, tick: u32, ticks: u32) -> bool {
    if let Some(previous) = *last {
        if tick.wrapping_sub(previous) < ticks {
            return false;
        }
    }
    *last = Some(tick);
    true
}
