use ferripak::audio::{self, Sound, Wave};

use crate::gameplay::{GameEvent, GameEventKind, GameSnapshot, entities::EnemyKind};

pub const MAX_CUES_PER_FRAME: usize = 2;
pub const MAX_QUEUED_CUES: usize = 24;
const MAX_TRACKED_VOICES: usize = 32;
const PEAK_GAIN_LIMIT: f32 = 0.8;
const FRAMES_PER_UPDATE: u32 = 800;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundCue {
    pub wave: Wave,
    pub from_hz: f32,
    pub to_hz: f32,
    pub seconds: f32,
    pub gain: f32,
}

impl SoundCue {
    fn sound(self) -> Sound {
        Sound {
            wave: self.wave,
            from_hz: self.from_hz,
            to_hz: self.to_hz,
            seconds: self.seconds,
            volume: self.gain,
        }
    }

    fn valid(self) -> bool {
        self.seconds > 0.0
            && self.seconds <= 0.32
            && self.gain > 0.0
            && self.gain <= 0.1
            && self.from_hz >= 0.0
            && self.from_hz <= 2_000.0
            && self.to_hz >= 0.0
            && self.to_hz <= 2_000.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScheduledCue {
    sound: SoundCue,
    delay: u8,
    priority: u8,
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
        self.volume * (0.001 / self.volume).powf(elapsed as f32 / self.total_frames as f32)
    }
}

#[derive(Default)]
struct Coalesced {
    shot: bool,
    enemy_hit: bool,
    enemy_kill: bool,
    shield_damaged: bool,
    shield_broken: bool,
    absorption: bool,
    dive: bool,
}

pub struct FxAudio {
    queued: [Option<ScheduledCue>; MAX_QUEUED_CUES],
    queued_len: usize,
    voices: [VoiceBudget; MAX_TRACKED_VOICES],
    shield_cooldown: u8,
}

impl FxAudio {
    pub fn new() -> Self {
        Self {
            queued: [None; MAX_QUEUED_CUES],
            queued_len: 0,
            voices: [VoiceBudget::default(); MAX_TRACKED_VOICES],
            shield_cooldown: 0,
        }
    }

    pub fn dispatch(&mut self, events: &[GameEvent], ui_changed: bool) {
        self.queue_events(events, ui_changed);
        self.play_ready();
    }

    pub fn queue_events(&mut self, events: &[GameEvent], ui_changed: bool) {
        self.queue_frame_events(events, ui_changed, None);
    }

    pub fn dispatch_frame(
        &mut self,
        events: &[GameEvent],
        ui_changed: bool,
        previous: &GameSnapshot,
        current: &GameSnapshot,
    ) {
        self.queue_frame_events(events, ui_changed, Some((previous, current)));
        self.play_ready();
    }

    pub fn queue_frame_events(
        &mut self,
        events: &[GameEvent],
        ui_changed: bool,
        snapshots: Option<(&GameSnapshot, &GameSnapshot)>,
    ) {
        self.advance_frame();
        let mut coalesced = Coalesced::default();
        for event in events {
            if self.should_coalesce(event.kind, &mut coalesced) {
                continue;
            }
            self.enqueue_event(*event);
        }
        if ui_changed {
            self.enqueue(cue(Wave::Sine, 330.0, 660.0, 0.06, 0.07), 0, 2);
        }
        if let Some((previous, current)) = snapshots {
            self.enqueue_presentation_cues(events, previous, current);
        }
    }

    pub fn queued_cues(&self) -> impl Iterator<Item = SoundCue> + '_ {
        self.queued[..self.queued_len]
            .iter()
            .flatten()
            .map(|scheduled| scheduled.sound)
    }

    fn should_coalesce(&self, kind: GameEventKind, seen: &mut Coalesced) -> bool {
        let entry = match kind {
            GameEventKind::ShotFired => &mut seen.shot,
            GameEventKind::EnemyHit => &mut seen.enemy_hit,
            GameEventKind::EnemyKilled => &mut seen.enemy_kill,
            GameEventKind::ShieldDamaged => &mut seen.shield_damaged,
            GameEventKind::ShieldBroken => &mut seen.shield_broken,
            GameEventKind::MatchingAbsorption => &mut seen.absorption,
            GameEventKind::DiveTelegraph => &mut seen.dive,
            _ => return false,
        };
        let already_seen = *entry;
        *entry = true;
        already_seen
    }

    fn enqueue_presentation_cues(
        &mut self,
        events: &[GameEvent],
        previous: &GameSnapshot,
        current: &GameSnapshot,
    ) {
        let has_kill = events
            .iter()
            .any(|event| event.kind == GameEventKind::EnemyKilled);
        let has_hit = events
            .iter()
            .any(|event| event.kind == GameEventKind::EnemyHit);
        let has_absorption = events
            .iter()
            .any(|event| event.kind == GameEventKind::MatchingAbsorption);
        if has_kill {
            for (before, after) in previous
                .entities
                .enemies
                .iter()
                .zip(&current.entities.enemies)
            {
                if !before.active || after.active || before.hit_points == 0 {
                    continue;
                }
                match before.kind {
                    EnemyKind::Bulwark => {
                        self.enqueue(cue(Wave::Noise, 0.0, 0.0, 0.025, 0.025), 0, 3);
                    }
                    EnemyKind::Leader => {
                        self.enqueue(cue(Wave::Sine, 660.0, 990.0, 0.10, 0.06), 0, 4);
                    }
                    _ => {}
                }
            }
        }
        if has_hit {
            let leader_hit = previous
                .entities
                .enemies
                .iter()
                .zip(&current.entities.enemies)
                .any(|(before, after)| {
                    before.active
                        && before.kind == EnemyKind::Leader
                        && after.active
                        && after.hit_points < before.hit_points
                });
            if leader_hit {
                self.enqueue(cue(Wave::Sine, 330.0, 330.0, 0.05, 0.05), 0, 3);
            }
        }
        if has_absorption {
            self.enqueue_charge_milestones(events, previous.player.beam_charge);
        }
        if has_kill {
            let before = previous.combat.combo_multiplier;
            let after = current.combat.combo_multiplier;
            if before < 4 && after >= 4 {
                for (delay, pitch) in [(0, 660.0), (2, 784.0), (4, 988.0)] {
                    self.enqueue(cue(Wave::Sine, pitch, pitch, 0.055, 0.055), delay, 3);
                }
            }
        }
    }

    fn enqueue_charge_milestones(&mut self, events: &[GameEvent], initial_charge: u8) {
        let mut charge = initial_charge;
        for event in events
            .iter()
            .filter(|event| event.kind == GameEventKind::MatchingAbsorption)
        {
            let next_charge = charge
                .saturating_add(event.value.min(u8::MAX as u32) as u8)
                .min(100);
            let crossed = [25, 50, 75, 100]
                .into_iter()
                .any(|threshold| charge < threshold && next_charge >= threshold);
            if crossed {
                for (delay, pitch) in [(0, 523.0), (2, 659.0), (4, 784.0)] {
                    self.enqueue(cue(Wave::Sine, pitch, pitch, 0.055, 0.055), delay, 4);
                }
            }
            charge = next_charge;
        }
    }

    fn enqueue_event(&mut self, event: GameEvent) {
        if event.kind == GameEventKind::ShieldDamaged && self.shield_cooldown > 0 {
            return;
        }
        let Some(primary) = cue_for(event) else {
            return;
        };
        let priority = priority(event.kind);
        if event.kind == GameEventKind::WaveCleared {
            for (delay, pitch) in [(0, 523.0), (3, 659.0), (6, 784.0), (9, 1047.0)] {
                self.enqueue(cue(Wave::Sine, pitch, pitch, 0.08, 0.07), delay, priority);
            }
            return;
        }
        self.enqueue(primary, 0, priority);
        match event.kind {
            GameEventKind::ShieldDamaged => {
                self.enqueue(cue(Wave::Sine, 160.0, 160.0, 0.045, 0.035), 0, priority);
                self.shield_cooldown = 3;
            }
            GameEventKind::ShieldBroken => {
                self.enqueue(cue(Wave::Sine, 90.0, 180.0, 0.11, 0.055), 0, priority);
                self.shield_cooldown = 3;
            }
            GameEventKind::BeamFired => {
                self.enqueue(cue(Wave::Noise, 0.0, 0.0, 0.04, 0.025), 0, priority);
            }
            _ => {}
        }
    }

    fn enqueue(&mut self, sound: SoundCue, delay: u8, priority: u8) {
        if !sound.valid() {
            return;
        }
        let scheduled = ScheduledCue {
            sound,
            delay,
            priority,
        };
        if self.queued_len < self.queued.len() {
            self.queued[self.queued_len] = Some(scheduled);
            self.queued_len += 1;
            return;
        }
        let Some((index, lowest)) = self
            .queued
            .iter()
            .enumerate()
            .filter_map(|(index, cue)| cue.map(|cue| (index, cue)))
            .min_by_key(|(_, cue)| cue.priority)
        else {
            return;
        };
        if priority > lowest.priority {
            self.queued[index] = Some(scheduled);
        }
    }

    fn advance_frame(&mut self) {
        self.shield_cooldown = self.shield_cooldown.saturating_sub(1);
        for cue in self.queued[..self.queued_len].iter_mut().flatten() {
            cue.delay = cue.delay.saturating_sub(1);
        }
        for voice in &mut self.voices {
            voice.frames_left = voice.frames_left.saturating_sub(FRAMES_PER_UPDATE);
            if voice.frames_left == 0 {
                *voice = VoiceBudget::default();
            }
        }
    }

    fn play_ready(&mut self) {
        for _ in 0..MAX_CUES_PER_FRAME {
            let next = self
                .queued
                .iter()
                .enumerate()
                .filter_map(|(index, cue)| cue.map(|cue| (index, cue)))
                .filter(|(_, cue)| cue.delay == 0 && self.can_reserve(cue.sound))
                .max_by_key(|(_, cue)| cue.priority);
            let Some((index, scheduled)) = next else {
                break;
            };
            if !self.reserve_voice(scheduled.sound) {
                break;
            }
            #[cfg(target_arch = "wasm32")]
            audio::play(scheduled.sound.sound());
            #[cfg(not(target_arch = "wasm32"))]
            let _ = scheduled.sound.sound();
            self.remove(index);
        }
    }

    fn can_reserve(&self, sound: SoundCue) -> bool {
        self.voices.iter().any(|voice| voice.frames_left == 0)
            && self
                .voices
                .iter()
                .map(|voice| voice.current_gain())
                .sum::<f32>()
                + sound.gain
                <= PEAK_GAIN_LIMIT
    }

    fn reserve_voice(&mut self, sound: SoundCue) -> bool {
        let Some(slot) = self.voices.iter().position(|voice| voice.frames_left == 0) else {
            return false;
        };
        if !self.can_reserve(sound) {
            return false;
        }
        let frames = (sound.seconds * audio::SAMPLE_RATE as f32) as u32;
        self.voices[slot] = VoiceBudget {
            volume: sound.gain,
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

pub fn cue_for(event: GameEvent) -> Option<SoundCue> {
    use GameEventKind as Kind;
    match event.kind {
        Kind::TickAdvanced => None,
        Kind::Started | Kind::Paused | Kind::Resumed => {
            Some(cue(Wave::Sine, 330.0, 660.0, 0.06, 0.07))
        }
        Kind::WaveStarted => Some(cue(Wave::Sine, 220.0, 165.0, 0.10, 0.055)),
        Kind::LeaderEntered => Some(cue(Wave::Sine, 110.0, 110.0, 0.18, 0.08)),
        Kind::ShotFired => Some(cue(Wave::Sine, 720.0, 420.0, 0.045, 0.06)),
        Kind::EnemyHit | Kind::EnemyKilled => Some(cue(Wave::Sine, 440.0, 880.0, 0.075, 0.08)),
        Kind::MatchingAbsorption => Some(cue(Wave::Sine, 180.0, 540.0, 0.12, 0.075)),
        Kind::ShieldDamaged => Some(cue(Wave::Noise, 0.0, 0.0, 0.035, 0.055)),
        Kind::ShieldBroken => Some(cue(Wave::Noise, 0.0, 0.0, 0.055, 0.045)),
        Kind::PhaseChanged if event.value == 0 => Some(cue(Wave::Sine, 260.0, 390.0, 0.07, 0.06)),
        Kind::PhaseChanged => Some(cue(Wave::Sine, 390.0, 260.0, 0.07, 0.06)),
        Kind::BeamFired => Some(cue(Wave::Sine, 90.0, 880.0, 0.32, 0.10)),
        Kind::BeamKilled => Some(cue(Wave::Noise, 0.0, 0.0, 0.04, 0.025)),
        Kind::DiveTelegraph => Some(cue(Wave::Sine, 220.0, 165.0, 0.10, 0.055)),
        Kind::WaveCleared => Some(cue(Wave::Sine, 523.0, 523.0, 0.08, 0.07)),
        Kind::StageCleared => Some(cue(Wave::Sine, 130.0, 130.0, 0.18, 0.08)),
        Kind::Damaged => Some(cue(Wave::Sine, 260.0, 130.0, 0.22, 0.09)),
        Kind::GameOver => Some(cue(Wave::Sine, 110.0, 110.0, 0.20, 0.09)),
    }
}

fn priority(kind: GameEventKind) -> u8 {
    use GameEventKind as Kind;
    match kind {
        Kind::GameOver | Kind::Damaged => 7,
        Kind::StageCleared => 6,
        Kind::BeamFired | Kind::BeamKilled | Kind::WaveCleared => 5,
        Kind::ShieldBroken | Kind::ShieldDamaged | Kind::MatchingAbsorption => 4,
        Kind::EnemyHit | Kind::EnemyKilled | Kind::LeaderEntered => 3,
        Kind::Started | Kind::Paused | Kind::Resumed | Kind::WaveStarted => 2,
        Kind::ShotFired | Kind::PhaseChanged | Kind::DiveTelegraph => 1,
        Kind::TickAdvanced => 0,
    }
}

fn cue(wave: Wave, from_hz: f32, to_hz: f32, seconds: f32, gain: f32) -> SoundCue {
    SoundCue {
        wave,
        from_hz,
        to_hz,
        seconds,
        gain,
    }
}
