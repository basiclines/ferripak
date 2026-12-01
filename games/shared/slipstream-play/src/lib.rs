//! Drives the shared Slipstream Bevy ECS rules on Ferripak: Hangar ship selection, Race loop,
//! Results podium, digital + analog RetroPad controls, controller rumble, player profile,
//! friendly RetroArch control labels, synthesized sound effects, save states and best-time saves.

use ferripak::audio::{self, Sound, Wave};
use ferripak::button::*;
use ferripak::{Language, save, sys};
use slipstream_ecs::{
    Biome, EventKind, Input, RacePhase, RaceSnapshot, RaceWorld, SHIPS, Settings, Weapon,
    next_seed_for_biome, track::Track,
};

const SAVE_MAGIC: [u8; 4] = *b"SLIP";
const STATE_MAGIC: [u8; 4] = *b"SSP1";
const SPEEDS: [u16; 3] = [600, 800, 1000];
const LAP_CHOICES: [u8; 4] = [1, 2, 3, 5];

// Synthesized sound effects via Ferripak's 48 kHz audio mixer.
const SND_TICK: Sound = Sound { wave: Wave::Sine, from_hz: 520.0, to_hz: 660.0, seconds: 0.04, volume: 0.14 };
const SND_CONFIRM: Sound = Sound { wave: Wave::Sine, from_hz: 440.0, to_hz: 880.0, seconds: 0.10, volume: 0.22 };
const SND_COUNTDOWN: Sound = Sound { wave: Wave::Sine, from_hz: 440.0, to_hz: 430.0, seconds: 0.14, volume: 0.22 };
const SND_GO: Sound = Sound { wave: Wave::Sine, from_hz: 880.0, to_hz: 1175.0, seconds: 0.24, volume: 0.26 };
const SND_BOOST_TONE: Sound = Sound { wave: Wave::Sine, from_hz: 260.0, to_hz: 960.0, seconds: 0.34, volume: 0.24 };
const SND_BOOST_AIR: Sound = Sound { wave: Wave::Noise, from_hz: 0.0, to_hz: 0.0, seconds: 0.28, volume: 0.14 };
const SND_PICKUP: Sound = Sound { wave: Wave::Sine, from_hz: 620.0, to_hz: 1240.0, seconds: 0.12, volume: 0.22 };
const SND_SEEKER: Sound = Sound { wave: Wave::Sine, from_hz: 1100.0, to_hz: 320.0, seconds: 0.22, volume: 0.22 };
const SND_MINE: Sound = Sound { wave: Wave::Sine, from_hz: 240.0, to_hz: 150.0, seconds: 0.12, volume: 0.22 };
const SND_PULSE: Sound = Sound { wave: Wave::Sine, from_hz: 1400.0, to_hz: 220.0, seconds: 0.18, volume: 0.24 };
const SND_HIT_THUD: Sound = Sound { wave: Wave::Sine, from_hz: 160.0, to_hz: 55.0, seconds: 0.22, volume: 0.28 };
const SND_HIT_NOISE: Sound = Sound { wave: Wave::Noise, from_hz: 0.0, to_hz: 0.0, seconds: 0.16, volume: 0.20 };
const SND_EXPLODE: Sound = Sound { wave: Wave::Noise, from_hz: 0.0, to_hz: 0.0, seconds: 0.45, volume: 0.30 };
const SND_RESPAWN: Sound = Sound { wave: Wave::Sine, from_hz: 320.0, to_hz: 760.0, seconds: 0.22, volume: 0.20 };
const SND_LAP: Sound = Sound { wave: Wave::Sine, from_hz: 660.0, to_hz: 990.0, seconds: 0.22, volume: 0.24 };
const SND_FINISH: Sound = Sound { wave: Wave::Sine, from_hz: 523.0, to_hz: 1046.0, seconds: 0.40, volume: 0.28 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Hangar,
    Race,
    Results,
}

#[derive(Clone, Debug)]
pub struct StandingEntry {
    pub ship: usize,
    pub is_local: bool,
    pub finish_time: Option<f32>,
    pub dnf: bool,
}

#[derive(Clone, Debug)]
pub struct ResultsView {
    pub winner_ship: usize,
    pub local_won: bool,
    pub local_place: usize,
    pub local_time: Option<f32>,
    pub best_time: Option<f32>,
    pub new_record: bool,
    pub celebration_secs: f32,
    pub standings: Vec<StandingEntry>,
}

pub struct FrameView<'a> {
    pub screen: Screen,
    pub frame: u64,
    pub pick: usize,
    pub settings: Settings,
    pub seed: u64,
    pub biome: Biome,
    pub ai_count: usize,
    pub paused: bool,
    pub select_pressed: bool,
    pub player_name: &'a str,
    pub language: Language,
    pub preview_track: &'a Track,
    pub race: Option<RaceSnapshot>,
    pub race_track: Option<&'a Track>,
    pub boost_pads: &'a [slipstream_ecs::track::Vec2],
    pub results: Option<&'a ResultsView>,
    pub best_time: Option<f32>,
}

pub struct Play {
    screen: Screen,
    frame: u64,
    held: u16,
    pick: usize,
    speed_idx: usize,
    lap_idx: usize,
    ai_count: usize,
    seed: u64,
    player_name: String,
    language: Language,
    preview_track: Track,
    race: Option<RaceWorld>,
    paused: bool,
    results: Option<ResultsView>,
    /// Best race times (in seconds, 0.0 means none) for 600, 800, 1000 km/h classes.
    best_times: [f32; 3],
    rumble_strong: f32,
    rumble_weak: f32,
}

impl Default for Play {
    fn default() -> Self {
        Self::new()
    }
}

impl Play {
    pub const STATE_CAPACITY: usize = 8192;

    pub fn new() -> Self {
        register_input_labels();
        let (pick, best_times) = load_save();
        let seed = next_seed_for_biome(0, Biome::Ocean);
        let preview_track = Track::generate(seed);
        let player_name = sanitize_username(ferripak::username().as_deref());
        let language = ferripak::language();
        Self {
            screen: Screen::Hangar,
            frame: 0,
            held: 0,
            pick,
            speed_idx: 2,
            lap_idx: 2,
            ai_count: 7,
            seed,
            player_name,
            language,
            preview_track,
            race: None,
            paused: false,
            results: None,
            best_times,
            rumble_strong: 0.0,
            rumble_weak: 0.0,
        }
    }

    pub fn settings(&self) -> Settings {
        Settings {
            speed: SPEEDS[self.speed_idx],
            laps: LAP_CHOICES[self.lap_idx],
        }
    }

    /// Handles RetroArch's Quick Menu "Restart": restarts the active race on the grid, or returns
    /// cleanly to the Hangar if not currently racing.
    pub fn reset(&mut self) {
        self.rumble_strong = 0.0;
        self.rumble_weak = 0.0;
        ferripak::rumble(0, 0.0, 0.0);
        self.held = 0;
        if self.screen == Screen::Race {
            self.start_race();
        } else {
            self.race = None;
            self.results = None;
            self.paused = false;
            self.screen = Screen::Hangar;
        }
    }

    /// Serializes the full Slipstream session (Hangar/Race/Results + ECS race world) for Save States & Rewind.
    pub fn save_state(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(2048);
        out.extend_from_slice(&STATE_MAGIC);
        let screen_byte = match self.screen {
            Screen::Hangar => 0u8,
            Screen::Race => 1,
            Screen::Results => 2,
        };
        out.push(screen_byte);
        out.extend_from_slice(&self.frame.to_le_bytes());
        out.push(self.pick as u8);
        out.push(self.speed_idx as u8);
        out.push(self.lap_idx as u8);
        out.push(self.ai_count as u8);
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.push(u8::from(self.paused));
        match &self.race {
            Some(w) => {
                let bytes = w.save_state();
                out.push(1);
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(&bytes);
            }
            None => out.push(0),
        }
        out
    }

    /// Restores a snapshot produced by [`Play::save_state`].
    pub fn load_state(&mut self, data: &[u8]) -> bool {
        let mut cur = 0usize;
        let take = |c: &mut usize, n: usize| -> Option<&[u8]> {
            let s = data.get(*c..*c + n)?;
            *c += n;
            Some(s)
        };
        let ru8 = |c: &mut usize| take(c, 1).map(|b| b[0]);
        let ru32 = |c: &mut usize| take(c, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let ru64 = |c: &mut usize| take(c, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));

        if take(&mut cur, 4) != Some(&STATE_MAGIC) {
            return false;
        }
        let Some(screen) = ru8(&mut cur).and_then(|b| match b {
            0 => Some(Screen::Hangar),
            1 => Some(Screen::Race),
            2 => Some(Screen::Results),
            _ => None,
        }) else {
            return false;
        };
        let (Some(frame), Some(pick), Some(speed_idx), Some(lap_idx), Some(ai_count), Some(seed), Some(paused), Some(has_race)) = (
            ru64(&mut cur),
            ru8(&mut cur).map(|v| v as usize),
            ru8(&mut cur).map(|v| v as usize),
            ru8(&mut cur).map(|v| v as usize),
            ru8(&mut cur).map(|v| v as usize),
            ru64(&mut cur),
            ru8(&mut cur).map(|v| v != 0),
            ru8(&mut cur),
        ) else {
            return false;
        };
        if pick >= SHIPS.len() || speed_idx >= SPEEDS.len() || lap_idx >= LAP_CHOICES.len() || ai_count > 7 {
            return false;
        }
        let mut race = match has_race {
            0 => None,
            1 => {
                let Some(len) = ru32(&mut cur).map(|v| v as usize) else { return false };
                let Some(slice) = take(&mut cur, len) else { return false };
                let Some(world) = RaceWorld::load_state(slice) else { return false };
                Some(world)
            }
            _ => return false,
        };
        if cur != data.len() {
            return false;
        }

        self.screen = screen;
        self.frame = frame;
        self.pick = pick;
        self.speed_idx = speed_idx;
        self.lap_idx = lap_idx;
        self.ai_count = ai_count;
        if self.seed != seed {
            self.seed = seed;
            self.preview_track = Track::generate(seed);
        }
        self.paused = paused;
        self.results = None;
        if screen == Screen::Results
            && let Some(ref mut w) = race
        {
            let snap = w.snapshot();
            self.enter_results(&snap);
        }
        self.race = race;
        self.rumble_strong = 0.0;
        self.rumble_weak = 0.0;
        ferripak::rumble(0, 0.0, 0.0);
        true
    }

    pub fn update(&mut self) -> FrameView<'_> {
        self.frame += 1;
        let mut held = ferripak::buttons(0);
        let (stick_x, stick_y) = ferripak::stick_left(0);

        // Allow left analog stick navigation in Hangar and Results menus too.
        if self.screen != Screen::Race {
            if stick_x < -0.5 {
                held |= LEFT;
            } else if stick_x > 0.5 {
                held |= RIGHT;
            }
            if stick_y < -0.5 {
                held |= UP;
            } else if stick_y > 0.5 {
                held |= DOWN;
            }
        }

        let pressed = held & !self.held;
        self.held = held;
        let select_pressed = pressed & SELECT != 0;

        match self.screen {
            Screen::Hangar => {
                self.stop_rumble();
                self.update_hangar(pressed);
            }
            Screen::Race => self.update_race(held, pressed, stick_x),
            Screen::Results => {
                self.stop_rumble();
                self.update_results(pressed);
            }
        }

        let race_snap = self.race.as_mut().map(RaceWorld::snapshot);
        let (race_track, boost_pads) = match &self.race {
            Some(w) => (Some(w.track()), w.boost_pads()),
            None => (None, &[][..]),
        };
        let best = self.best_times[self.speed_idx];

        FrameView {
            screen: self.screen,
            frame: self.frame,
            pick: self.pick,
            settings: self.settings(),
            seed: self.seed,
            biome: Biome::from_seed(self.seed),
            ai_count: self.ai_count,
            paused: self.paused,
            select_pressed,
            player_name: &self.player_name,
            language: self.language,
            preview_track: &self.preview_track,
            race: race_snap,
            race_track,
            boost_pads,
            results: self.results.as_ref(),
            best_time: (best > 0.0).then_some(best),
        }
    }

    fn stop_rumble(&mut self) {
        self.rumble_strong = 0.0;
        self.rumble_weak = 0.0;
        ferripak::rumble(0, 0.0, 0.0);
    }

    fn update_hangar(&mut self, pressed: u16) {
        if pressed & LEFT != 0 {
            self.pick = (self.pick + SHIPS.len() - 1) % SHIPS.len();
            audio::play(SND_TICK);
        } else if pressed & RIGHT != 0 {
            self.pick = (self.pick + 1) % SHIPS.len();
            audio::play(SND_TICK);
        }
        if pressed & UP != 0 {
            self.speed_idx = (self.speed_idx + 1) % SPEEDS.len();
            audio::play(SND_TICK);
        } else if pressed & DOWN != 0 {
            self.speed_idx = (self.speed_idx + SPEEDS.len() - 1) % SPEEDS.len();
            audio::play(SND_TICK);
        }
        if pressed & (L | R) != 0 {
            let next_biome = match Biome::from_seed(self.seed) {
                Biome::Ocean => Biome::Desert,
                Biome::Desert => Biome::Orbit,
                Biome::Orbit => Biome::Ocean,
            };
            self.seed = next_seed_for_biome(self.seed, next_biome);
            self.preview_track = Track::generate(self.seed);
            audio::play(SND_TICK);
        }
        if pressed & X != 0 {
            self.lap_idx = (self.lap_idx + 1) % LAP_CHOICES.len();
            audio::play(SND_TICK);
        }
        if pressed & Y != 0 {
            self.ai_count = if self.ai_count == 0 { 7 } else { 0 };
            audio::play(SND_TICK);
        }
        if pressed & (A | START) != 0 {
            audio::play(SND_CONFIRM);
            save_state(self.pick, self.best_times);
            self.start_race();
        }
    }

    fn start_race(&mut self) {
        self.race = Some(RaceWorld::new(
            self.seed,
            self.settings(),
            self.pick,
            self.ai_count,
        ));
        self.paused = false;
        self.results = None;
        self.screen = Screen::Race;
    }

    fn update_race(&mut self, held: u16, pressed: u16, stick_x: f32) {
        if pressed & START != 0 {
            self.paused = !self.paused;
            audio::play(SND_TICK);
            if self.paused {
                self.stop_rumble();
            }
            return;
        }
        if self.paused {
            self.stop_rumble();
            if pressed & A != 0 {
                self.paused = false;
                audio::play(SND_TICK);
            } else if pressed & B != 0 {
                audio::play(SND_CONFIRM);
                self.start_race();
            } else if pressed & (L | Y) != 0 {
                audio::play(SND_TICK);
                self.paused = false;
                self.race = None;
                self.screen = Screen::Hangar;
            }
            return;
        }

        // Smooth analog stick steering + R2/L2 analog triggers seamlessly blended with D-pad/A/B.
        let analog_steer = ferripak::apply_deadzone(stick_x, 0.14);
        let digital_steer = (held & RIGHT != 0) as i32 as f32 - (held & LEFT != 0) as i32 as f32;
        let steer = if analog_steer.abs() > digital_steer.abs() {
            analog_steer
        } else {
            digital_steer
        };
        let throttle = ferripak::trigger_right(0).max(if held & (UP | A) != 0 { 1.0 } else { 0.0 });
        let brake = ferripak::trigger_left(0).max(if held & (DOWN | B) != 0 { 1.0 } else { 0.0 });

        let input = Input {
            throttle,
            brake,
            steer,
            fire: held & (X | Y | R) != 0,
        };

        let Some(race) = self.race.as_mut() else {
            self.screen = Screen::Hangar;
            return;
        };
        race.step(input);
        let snap = race.snapshot();

        // Trigger audio & haptic rumble for global or local-pilot events.
        let local_id = snap
            .racers
            .iter()
            .find(|r| r.is_local)
            .map_or(1, |r| r.id);
        for ev in &snap.events {
            let is_local = ev.pilot == local_id || ev.pilot == 0;
            match ev.kind {
                EventKind::CountdownTick(_) => audio::play(SND_COUNTDOWN),
                EventKind::Go => {
                    audio::play(SND_GO);
                    self.rumble_weak = self.rumble_weak.max(0.35);
                }
                EventKind::Boost if is_local => {
                    audio::play(SND_BOOST_TONE);
                    audio::play(SND_BOOST_AIR);
                    self.rumble_strong = self.rumble_strong.max(0.35);
                    self.rumble_weak = self.rumble_weak.max(0.85);
                }
                EventKind::Pickup(_) if is_local => {
                    audio::play(SND_PICKUP);
                    self.rumble_weak = self.rumble_weak.max(0.30);
                }
                EventKind::Fire(weapon) if is_local => {
                    match weapon {
                        Weapon::Seeker => {
                            audio::play(SND_SEEKER);
                            audio::play(SND_HIT_NOISE);
                        }
                        Weapon::Mine => audio::play(SND_MINE),
                        Weapon::Pulse => audio::play(SND_PULSE),
                    }
                    self.rumble_strong = self.rumble_strong.max(0.45);
                    self.rumble_weak = self.rumble_weak.max(0.30);
                }
                EventKind::Hit if is_local => {
                    audio::play(SND_HIT_THUD);
                    audio::play(SND_HIT_NOISE);
                    self.rumble_strong = self.rumble_strong.max(0.85);
                    self.rumble_weak = self.rumble_weak.max(0.45);
                }
                EventKind::Destroyed if is_local => {
                    audio::play(SND_HIT_THUD);
                    audio::play(SND_EXPLODE);
                    self.rumble_strong = 1.0;
                    self.rumble_weak = 0.95;
                }
                EventKind::Respawned if is_local => audio::play(SND_RESPAWN),
                EventKind::LapComplete(_) if is_local => {
                    audio::play(SND_LAP);
                    self.rumble_weak = self.rumble_weak.max(0.40);
                }
                EventKind::Finished if is_local => {
                    audio::play(SND_FINISH);
                    self.rumble_weak = self.rumble_weak.max(0.50);
                }
                _ => {}
            }
        }

        // Gentle boost rumble hum while turbo is active.
        let boost_hum = snap
            .racers
            .iter()
            .find(|r| r.is_local)
            .map_or(0.0, |r| slipstream_ecs::boost_strength(r.boost) * 0.25);
        ferripak::rumble(0, self.rumble_strong, self.rumble_weak.max(boost_hum));
        self.rumble_strong = (self.rumble_strong - 0.06).max(0.0);
        self.rumble_weak = (self.rumble_weak - 0.05).max(0.0);

        if snap.phase == RacePhase::Finished {
            self.stop_rumble();
            self.enter_results(&snap);
        }
    }

    fn enter_results(&mut self, snap: &RaceSnapshot) {
        let standings: Vec<StandingEntry> = snap
            .standings
            .iter()
            .map(|&idx| {
                let r = &snap.racers[idx];
                StandingEntry {
                    ship: r.ship,
                    is_local: r.is_local,
                    finish_time: r.finish_time,
                    dnf: r.dnf,
                }
            })
            .collect();
        let winner = standings.first();
        let winner_ship = winner.map_or(self.pick, |w| w.ship);
        let local_won = winner.is_some_and(|w| w.is_local && w.finish_time.is_some());
        let local_place = standings
            .iter()
            .position(|s| s.is_local)
            .map_or(standings.len(), |i| i + 1);
        let local_time = standings.iter().find(|s| s.is_local).and_then(|s| s.finish_time);

        let mut new_record = false;
        if let Some(t) = local_time
            && (self.best_times[self.speed_idx] <= 0.0 || t < self.best_times[self.speed_idx])
        {
            self.best_times[self.speed_idx] = t;
            new_record = true;
            save_state(self.pick, self.best_times);
        }
        let best = self.best_times[self.speed_idx];
        self.results = Some(ResultsView {
            winner_ship,
            local_won,
            local_place,
            local_time,
            best_time: (best > 0.0).then_some(best),
            new_record,
            celebration_secs: 0.0,
            standings,
        });
        self.screen = Screen::Results;
    }

    fn update_results(&mut self, pressed: u16) {
        if let Some(res) = self.results.as_mut() {
            res.celebration_secs = (res.celebration_secs + slipstream_ecs::STEP).min(9.0);
        }
        if pressed & (A | START) != 0 {
            audio::play(SND_CONFIRM);
            self.seed = self.seed.wrapping_add(1);
            self.preview_track = Track::generate(self.seed);
            self.start_race();
        } else if pressed & B != 0 {
            audio::play(SND_TICK);
            self.race = None;
            self.results = None;
            self.screen = Screen::Hangar;
        }
    }
}

pub fn format_time(t: f32) -> String {
    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
    let cs = (t * 100.0) as u32;
    format!("{}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

/// Sanitizes RetroArch's nickname into a crisp uppercase HUD badge (fallback `"YOU"`).
pub fn sanitize_username(raw: Option<&str>) -> String {
    let clean: String = raw
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' '))
        .take(12)
        .collect::<String>()
        .trim()
        .to_ascii_uppercase();
    if clean.is_empty() { "YOU".into() } else { clean }
}

fn register_input_labels() {
    ferripak::set_button_label(0, LEFT, "Steer Left / Prev Ship");
    ferripak::set_button_label(0, RIGHT, "Steer Right / Next Ship");
    ferripak::set_button_label(0, UP, "Accelerate / Speed Up");
    ferripak::set_button_label(0, DOWN, "Brake / Speed Down");
    ferripak::set_button_label(0, A, "Accelerate / Confirm");
    ferripak::set_button_label(0, B, "Brake / Back");
    ferripak::set_button_label(0, X, "Fire Weapon / Laps");
    ferripak::set_button_label(0, Y, "Fire Weapon / Grid");
    ferripak::set_button_label(0, L, "Next Biome");
    ferripak::set_button_label(0, R, "Fire Weapon / Biome");
    ferripak::set_button_label(0, L2, "Analog Brake");
    ferripak::set_button_label(0, R2, "Analog Throttle");
    ferripak::set_button_label(0, START, "Pause / Start Race");
    ferripak::set_button_label(0, SELECT, "Cycle FX / Camera");
    ferripak::set_analog_label(0, sys::ANALOG_LEFT, sys::ANALOG_X, "Analog Steer");
}

fn load_save() -> (usize, [f32; 3]) {
    let mut buf = [0u8; 20];
    if save::read(&mut buf) < 17 || buf[..4] != SAVE_MAGIC {
        return (0, [0.0; 3]);
    }
    let pick = (buf[4] as usize).min(SHIPS.len() - 1);
    let mut times = [0.0f32; 3];
    for (i, slot) in times.iter_mut().enumerate() {
        let start = 5 + i * 4;
        let val = f32::from_le_bytes([buf[start], buf[start + 1], buf[start + 2], buf[start + 3]]);
        *slot = if val.is_finite() && val > 0.0 { val } else { 0.0 };
    }
    (pick, times)
}

fn save_state(pick: usize, best_times: [f32; 3]) {
    let mut buf = [0u8; 17];
    buf[..4].copy_from_slice(&SAVE_MAGIC);
    buf[4] = (pick % SHIPS.len()) as u8;
    for (i, &t) in best_times.iter().enumerate() {
        let start = 5 + i * 4;
        buf[start..start + 4].copy_from_slice(&t.to_le_bytes());
    }
    save::write(&buf);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_username_cleans_and_caps_retroarch_nicknames() {
        assert_eq!(sanitize_username(None), "YOU");
        assert_eq!(sanitize_username(Some("   ")), "YOU");
        assert_eq!(sanitize_username(Some("basiclines")), "BASICLINES");
        assert_eq!(sanitize_username(Some("Ace_Pilot-999999")), "ACE_PILOT-99");
        assert_eq!(sanitize_username(Some("🚀¡hola!")), "HOLA");
    }
}
