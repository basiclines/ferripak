use crate::gameplay::{GameEvent, GameEventKind};

const MAX_SOUNDS_PER_UPDATE: usize = 2;
const MAX_TRACKED_VOICES: usize = 8;
const MAX_CUE_MS: u16 = 240;
const MAX_CUE_VOLUME: f32 = 0.10;
const PEAK_GAIN_BUDGET: f32 = 0.65;
const FRAMES_PER_UPDATE: u32 = 800;
const COMBO_TIMEOUT_TICKS: u32 = 120;
const NEAR_MISS_COOLDOWN_TICKS: u32 = 30;
const REDIRECT_COOLDOWN_TICKS: u32 = 30;
const MAX_HUNTERS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Noise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundRequest {
    pub event: GameEventKind,
    pub wave: Wave,
    pub from_hz: u16,
    pub to_hz: u16,
    pub duration_ms: u16,
    pub volume: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CueBatch {
    cues: [Option<SoundRequest>; MAX_SOUNDS_PER_UPDATE],
    len: usize,
}

impl CueBatch {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = SoundRequest> + '_ {
        self.cues[..self.len].iter().flatten().copied()
    }

    fn push(&mut self, request: SoundRequest) {
        if self.len < MAX_SOUNDS_PER_UPDATE {
            self.cues[self.len] = Some(request);
            self.len += 1;
        }
    }
}

fn request(
    event: GameEventKind,
    wave: Wave,
    from_hz: u16,
    to_hz: u16,
    duration_ms: u16,
    volume: f32,
) -> SoundRequest {
    SoundRequest {
        event,
        wave,
        from_hz,
        to_hz,
        duration_ms: duration_ms.clamp(1, MAX_CUE_MS),
        volume: volume.clamp(0.0, MAX_CUE_VOLUME),
    }
}

pub fn request_for(event: GameEvent) -> [Option<SoundRequest>; 2] {
    use GameEventKind as Kind;
    let kind = event.kind;
    match kind {
        Kind::RunStarted | Kind::WaveStarted | Kind::StageStarted => {
            [Some(request(kind, Wave::Sine, 440, 660, 100, 0.06)), None]
        }
        Kind::AttractStarted => [Some(request(kind, Wave::Sine, 330, 440, 70, 0.035)), None],
        Kind::AttractLooped => [Some(request(kind, Wave::Sine, 523, 523, 80, 0.035)), None],
        Kind::DewCollected => [Some(request(kind, Wave::Sine, 520, 780, 90, 0.055)), None],
        Kind::ComboChanged => {
            let frequency = match event.value {
                2 => 660,
                3 => 784,
                4 => 988,
                _ => return [None, None],
            };
            [
                Some(request(kind, Wave::Sine, frequency, frequency, 55, 0.045)),
                None,
            ]
        }
        Kind::RibbonPlaced => [Some(request(kind, Wave::Sine, 330, 495, 80, 0.05)), None],
        Kind::RibbonExpired => [Some(request(kind, Wave::Sine, 440, 330, 60, 0.035)), None],
        Kind::HunterRedirected => [Some(request(kind, Wave::Sine, 740, 520, 100, 0.045)), None],
        Kind::GateCharged => {
            let charge = event.value.clamp(1, 3) as u16;
            let pitch = 220 + (charge - 1) * 110;
            [
                Some(request(kind, Wave::Sine, pitch, pitch * 2, 100, 0.05)),
                None,
            ]
        }
        Kind::NearMiss => [Some(request(kind, Wave::Sine, 880, 1040, 45, 0.04)), None],
        Kind::Hit => [
            Some(request(kind, Wave::Sine, 150, 75, 180, 0.07)),
            Some(request(kind, Wave::Noise, 0, 0, 25, 0.025)),
        ],
        Kind::Respawned => [Some(request(kind, Wave::Sine, 220, 330, 90, 0.04)), None],
        Kind::WardenTelegraph => [Some(request(kind, Wave::Noise, 0, 0, 35, 0.035)), None],
        Kind::WardenPlateDisabled => [Some(request(kind, Wave::Sine, 180, 360, 90, 0.06)), None],
        Kind::Paused | Kind::Resumed => [Some(request(kind, Wave::Sine, 330, 330, 60, 0.04)), None],
        Kind::GameOver => [Some(request(kind, Wave::Sine, 330, 110, 220, 0.07)), None],
        Kind::WaveCleared => [Some(request(kind, Wave::Sine, 523, 523, 80, 0.065)), None],
        Kind::WardenDefeated => [Some(request(kind, Wave::Sine, 523, 523, 80, 0.07)), None],
        Kind::TickAdvanced | Kind::PlayerMoved | Kind::GateOpened | Kind::StageCleared => {
            [None, None]
        }
    }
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
    count: usize,
    next: usize,
}

#[derive(Debug, Default)]
pub struct FxAudio {
    voices: [TrackedVoice; MAX_TRACKED_VOICES],
    near_miss_ticks: [Option<u32>; MAX_HUNTERS],
    redirect_ticks: [Option<u32>; MAX_HUNTERS],
    last_combo: u32,
    last_combo_tick: Option<u32>,
    combo: u8,
    update: u64,
    stinger: Option<Stinger>,
}

impl FxAudio {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_voices(&self) -> usize {
        self.voices
            .iter()
            .filter(|voice| voice.frames_left > 0)
            .count()
    }

    pub fn tracked_gain(&self) -> f32 {
        self.voices.iter().map(|voice| voice.gain).sum()
    }

    pub fn schedule(&mut self, events: &[GameEvent]) -> CueBatch {
        self.update = self.update.wrapping_add(1);
        self.advance_voices();
        self.start_stinger(events);

        let mut batch = CueBatch::default();
        if let Some(stinger) = self.next_stinger_request() {
            if self.admit(stinger, &mut batch) {
                self.advance_stinger();
            }
        }

        for event in events {
            if self.is_stinger_event(event.kind) || !self.cooldown_ready(*event) {
                continue;
            }
            if event.kind == GameEventKind::ComboChanged && !self.combo_is_new(*event) {
                continue;
            }
            if event.kind == GameEventKind::Hit {
                self.last_combo = 0;
                self.last_combo_tick = None;
                self.combo = 1;
            }
            let requests = requests_for_combo(*event, self.combo);
            for candidate in requests.into_iter().flatten() {
                if !self.admit(candidate, &mut batch) {
                    break;
                }
            }
            if event.kind == GameEventKind::ComboChanged {
                self.combo = event.value.clamp(1, 4) as u8;
            }
            if batch.len() == MAX_SOUNDS_PER_UPDATE {
                break;
            }
        }
        batch
    }

    pub fn update(&mut self, events: &[GameEvent]) {
        let batch = self.schedule(events);
        #[cfg(target_arch = "wasm32")]
        for request in batch.iter() {
            ferripak::audio::play(ferripak::audio::Sound {
                wave: match request.wave {
                    Wave::Sine => ferripak::audio::Wave::Sine,
                    Wave::Noise => ferripak::audio::Wave::Noise,
                },
                from_hz: f32::from(request.from_hz),
                to_hz: f32::from(request.to_hz),
                seconds: f32::from(request.duration_ms) / 1000.0,
                volume: request.volume,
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
        let event = events.iter().find_map(|event| match event.kind {
            GameEventKind::GameOver => Some((event.kind, [330, 220, 110], 3)),
            GameEventKind::WardenDefeated | GameEventKind::WaveCleared => {
                Some((event.kind, [523, 659, 784], 3))
            }
            GameEventKind::WaveStarted | GameEventKind::StageStarted => {
                Some((event.kind, [440, 660, 0], 2))
            }
            _ => None,
        });
        if let Some((kind, notes, count)) = event {
            self.stinger = Some(Stinger {
                event: kind,
                notes,
                count,
                next: 0,
            });
        }
    }

    fn next_stinger_request(&self) -> Option<SoundRequest> {
        let stinger = self.stinger?;
        let frequency = stinger.notes[stinger.next];
        Some(request(
            stinger.event,
            Wave::Sine,
            frequency,
            frequency,
            80,
            if stinger.event == GameEventKind::GameOver {
                0.07
            } else {
                0.065
            },
        ))
    }

    fn advance_stinger(&mut self) {
        let Some(stinger) = self.stinger.as_mut() else {
            return;
        };
        stinger.next += 1;
        if stinger.next == stinger.count {
            self.stinger = None;
        }
    }

    fn is_stinger_event(&self, kind: GameEventKind) -> bool {
        matches!(
            kind,
            GameEventKind::WaveStarted
                | GameEventKind::WaveCleared
                | GameEventKind::WardenDefeated
                | GameEventKind::GameOver
                | GameEventKind::StageStarted
        )
    }

    fn cooldown_ready(&mut self, event: GameEvent) -> bool {
        let entity = usize::from(event.entity).min(MAX_HUNTERS - 1);
        match event.kind {
            GameEventKind::NearMiss => cooldown(
                &mut self.near_miss_ticks[entity],
                event.tick,
                NEAR_MISS_COOLDOWN_TICKS,
            ),
            GameEventKind::HunterRedirected => cooldown(
                &mut self.redirect_ticks[entity],
                event.tick,
                REDIRECT_COOLDOWN_TICKS,
            ),
            _ => true,
        }
    }

    fn combo_is_new(&mut self, event: GameEvent) -> bool {
        if self
            .last_combo_tick
            .is_some_and(|tick| event.tick.wrapping_sub(tick) >= COMBO_TIMEOUT_TICKS)
        {
            self.last_combo = 0;
        }
        if event.value <= self.last_combo {
            return false;
        }
        self.last_combo = event.value;
        self.last_combo_tick = Some(event.tick);
        true
    }

    fn admit(&mut self, mut request: SoundRequest, batch: &mut CueBatch) -> bool {
        if batch.len() == MAX_SOUNDS_PER_UPDATE {
            return false;
        }
        let Some(index) = self.voices.iter().position(|voice| voice.frames_left == 0) else {
            return false;
        };
        let used_gain = self.tracked_gain();
        request.volume = request.volume.min((PEAK_GAIN_BUDGET - used_gain).max(0.0));
        if request.volume <= 0.0 {
            return false;
        }
        self.voices[index] = TrackedVoice {
            frames_left: u32::from(request.duration_ms) * 48,
            gain: request.volume,
        };
        batch.push(request);
        true
    }
}

fn requests_for_combo(event: GameEvent, combo: u8) -> [Option<SoundRequest>; 2] {
    let mut requests = request_for(event);
    if event.kind == GameEventKind::DewCollected {
        if let Some(request) = requests[0].as_mut() {
            request.from_hz = 520 + u16::from(combo.saturating_sub(1)) * 80;
        }
    }
    requests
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
