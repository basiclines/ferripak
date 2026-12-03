pub const STATE_SIZE: usize = 240;
const CELLS: usize = 96;
const ORB_SLOTS: usize = 3;
const BALL_RADIUS: f32 = 0.22;
const COURT_HALF_WIDTH: f32 = 8.0;
const DRAIN_Y: f32 = -9.5;
const PADDLE_Y: f32 = -8.2;
const PADDLE_HALF_WIDTH: f32 = 1.2;
const PADDLE_HALF_DEPTH: f32 = 0.19;
const PADDLE_LIMIT: f32 = 6.8;
const BASE_SEED: u32 = 0x5052_4953;
const LOW_24: u32 = 0x00ff_ffff;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameState {
    #[default]
    Title,
    Playing,
    StageClear,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputFrame {
    pub move_x: f32,
    pub precision: bool,
    /// One-tick action edge. The cartridge also supplies `held_buttons` for edge-safe input.
    pub launch: bool,
    pub launch_held: bool,
    pub pulse: bool,
    pub pause: bool,
    pub restart: bool,
    pub camera_toggle: bool,
    pub guide_toggle: bool,
    pub quality_cycle: bool,
    /// Holds authoritative motion while input and presentation options remain responsive.
    pub hit_stop: bool,
    pub qa_bot: bool,
    /// A, START and SELECT held bits, in bits 0, 1 and 2.
    pub held_buttons: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paddle {
    pub x: f32,
    pub velocity: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Orb {
    pub id: u32,
    pub active: bool,
    pub attached: bool,
    pub caught: bool,
    pub split: bool,
    pub grace_ticks: u8,
    pub remaining_lifetime: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brick {
    pub id: u16,
    pub hit_points: u8,
    pub prism_core: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guardian {
    pub segments: u8,
    pub ticks_until_sweep: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wave {
    pub stage: u16,
    pub wave: u8,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunRecord {
    pub score: u32,
    pub best_score: u32,
    pub lives: u8,
    pub highest_cleared_stage: u16,
    pub highest_cleared_wave: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameEventKind {
    #[default]
    Launch,
    PaddleHit,
    WallHit,
    BrickHit,
    PrismHit,
    OrbSplit,
    PulseCatch,
    PulseRelease,
    LifeLost,
    WaveCleared,
    StageCleared,
    GuardianTelegraph,
    GuardianBreak,
    Combo,
    Paused,
    Resumed,
    GameOver,
    Restarted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub entity_id: u32,
    pub position: [f32; 2],
    pub value: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameplaySnapshot {
    pub state: GameState,
    pub paddle: Paddle,
    pub orbs: Vec<Orb>,
    pub bricks: Vec<Brick>,
    pub guardian: Guardian,
    pub wave: Wave,
    pub record: RunRecord,
    pub tick: u64,
    pub combo: u16,
    pub combo_multiplier: u8,
    pub combo_half: bool,
    pub prism_palette_ticks: u16,
    pub attract: bool,
    pub stage_clear_ticks: u16,
    pub dynamic_camera: bool,
    pub path_guide: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StateError {
    #[default]
    InvalidLength,
    InvalidHeader,
    InvalidChecksum,
    InvalidPayload,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersistentRecord {
    pub best_score: u32,
    pub highest_cleared_stage: u16,
    pub highest_cleared_wave: u8,
}

#[derive(Clone, Copy)]
struct Hit {
    time: f32,
    normal: [f32; 2],
    cell: Option<usize>,
    paddle: bool,
    wall: bool,
}

pub struct Gameplay {
    snapshot: GameplaySnapshot,
    cells: [u8; CELLS],
    orb_slots: [Orb; ORB_SLOTS],
    rng: u32,
    presentation_rng: u32,
    combo_age: u8,
    launch_buffer: u16,
    catch_timer: u16,
    clear_timer: u16,
    previous_buttons: u8,
    paused_from: GameState,
    attract: bool,
    pulse_available: bool,
    persistent: PersistentRecord,
    persistence_dirty: bool,
}

impl Gameplay {
    pub fn new() -> Self {
        Self::with_seed(BASE_SEED)
    }

    pub fn with_seed(seed: u32) -> Self {
        let seed = nonzero(seed);
        let mut game = Self {
            snapshot: GameplaySnapshot {
                state: GameState::Title,
                orbs: Vec::with_capacity(ORB_SLOTS),
                bricks: Vec::with_capacity(CELLS),
                record: RunRecord {
                    lives: 3,
                    ..RunRecord::default()
                },
                wave: Wave {
                    wave: 1,
                    seed,
                    ..Wave::default()
                },
                ..GameplaySnapshot::default()
            },
            cells: [0; CELLS],
            orb_slots: [Orb::default(); ORB_SLOTS],
            rng: seed ^ 0xa341_316c,
            presentation_rng: (seed ^ 0xc801_3ea4) & LOW_24,
            combo_age: 0,
            launch_buffer: 0,
            catch_timer: 0,
            clear_timer: 0,
            previous_buttons: 0,
            paused_from: GameState::Playing,
            attract: false,
            pulse_available: true,
            persistent: PersistentRecord::default(),
            persistence_dirty: false,
        };
        if game.rng == 0 {
            game.rng = 1;
        }
        if game.presentation_rng == 0 {
            game.presentation_rng = 1;
        }
        game.sync_snapshot();
        game
    }

    pub fn with_persistent_record(mut self, record: PersistentRecord) -> Self {
        self.persistent = record;
        self.snapshot.record.best_score = record.best_score;
        self.snapshot.record.highest_cleared_stage = record.highest_cleared_stage;
        self.snapshot.record.highest_cleared_wave = u16::from(record.highest_cleared_wave);
        self
    }

    pub fn snapshot(&self) -> &GameplaySnapshot {
        &self.snapshot
    }

    pub fn previous_buttons(&self) -> u8 {
        self.previous_buttons
    }

    pub fn persistence_dirty(&self) -> bool {
        self.persistence_dirty
    }

    pub fn mark_persisted(&mut self) {
        self.persistence_dirty = false;
    }

    pub fn persistent_bytes(&self) -> [u8; 32] {
        encode_persistent(self.persistent)
    }

    pub fn reset(&mut self) {
        let persistent = self.persistent;
        let mut fresh = Self::with_seed(BASE_SEED).with_persistent_record(persistent);
        fresh.previous_buttons = self.previous_buttons;
        *self = fresh;
    }

    /// Runs one deterministic 60 Hz simulation tick.
    pub fn step(&mut self, input: InputFrame) -> Vec<GameEvent> {
        if self.snapshot.state != GameState::Paused && !input.hit_stop {
            self.snapshot.tick = self.snapshot.tick.wrapping_add(1);
        }
        if input.camera_toggle {
            self.snapshot.dynamic_camera = !self.snapshot.dynamic_camera;
        }
        if input.guide_toggle {
            self.snapshot.path_guide = !self.snapshot.path_guide;
        }
        let held = input.held_buttons & 0x07;
        let pressed = held & !self.previous_buttons;
        let launch = input.launch || input.pulse || pressed & 0x01 != 0;
        let pause = input.pause || pressed & 0x02 != 0;
        let quality = input.quality_cycle || pressed & 0x04 != 0;
        self.previous_buttons = held;
        let mut events = Vec::new();

        if input.hit_stop && !pause {
            if launch {
                self.launch_buffer = 1;
            }
            self.sync_snapshot();
            return events;
        }

        if pause && self.snapshot.state == GameState::Playing {
            self.paused_from = GameState::Playing;
            self.snapshot.state = GameState::Paused;
            events.push(event(
                GameEventKind::Paused,
                0,
                [self.snapshot.paddle.x, PADDLE_Y],
                0,
            ));
            self.sync_snapshot();
            return events;
        }
        if pause && self.snapshot.state == GameState::StageClear {
            self.paused_from = GameState::StageClear;
            self.snapshot.state = GameState::Paused;
            events.push(event(
                GameEventKind::Paused,
                0,
                [self.snapshot.paddle.x, PADDLE_Y],
                0,
            ));
            self.sync_snapshot();
            return events;
        }
        if self.snapshot.state == GameState::Paused {
            if pause {
                self.snapshot.state = self.paused_from;
                events.push(event(
                    GameEventKind::Resumed,
                    0,
                    [self.snapshot.paddle.x, PADDLE_Y],
                    0,
                ));
            }
            self.sync_snapshot();
            return events;
        }

        if self.snapshot.state == GameState::GameOver && (launch || pause || input.restart) {
            let best = self.persistent;
            let seed = self.snapshot.wave.seed;
            *self = Self::with_seed(seed).with_persistent_record(best);
            self.snapshot.tick = self.snapshot.tick.wrapping_add(1);
            self.start_run(false);
            if launch {
                self.run_play_tick(true, input.launch_held, &mut events);
            }
            events.push(event(GameEventKind::Restarted, 0, [0.0, PADDLE_Y], 0));
            self.sync_snapshot();
            return events;
        }

        let physical_action =
            !input.qa_bot && (launch || pause || quality || input.move_x.abs() > 0.05);
        if self.attract && physical_action {
            self.leave_attract();
        }

        if self.snapshot.state == GameState::Title {
            if !self.attract && (launch || pause || input.restart) {
                self.start_run(false);
                self.move_paddle(input.move_x, input.precision);
                self.run_play_tick(launch, input.launch_held, &mut events);
            } else if self.snapshot.tick >= 180 {
                self.begin_attract();
            }
            if self.attract {
                let bot = self.bot_input();
                self.move_paddle(bot.move_x, bot.precision);
                self.run_play_tick(bot.launch, true, &mut events);
            }
        } else if self.snapshot.state == GameState::StageClear {
            self.move_paddle(input.move_x, input.precision);
            if launch {
                self.launch_buffer = 8;
            }
            if self.clear_timer > 0 {
                self.clear_timer -= 1;
            }
            if self.clear_timer == 0 {
                self.advance_wave(&mut events);
            }
        } else if self.snapshot.state == GameState::Playing {
            if self.snapshot.wave.wave == 5 && self.snapshot.guardian.ticks_until_sweep == 1 {
                events.push(event(
                    GameEventKind::GuardianTelegraph,
                    0,
                    [0.0, 0.0],
                    self.snapshot.tick as u32,
                ));
            }
            self.move_paddle(input.move_x, input.precision);
            let mut action = launch;
            if !self.attract && !action && self.launch_buffer > 0 {
                self.launch_buffer -= 1;
                action = self.launch_buffer == 0;
            }
            if self.attract {
                let bot = self.bot_input();
                self.move_paddle(bot.move_x, bot.precision);
                self.run_play_tick(bot.launch, true, &mut events);
            } else {
                self.run_play_tick(action, input.launch_held, &mut events);
            }
        } else if self.snapshot.state == GameState::GameOver && self.attract {
            self.begin_attract();
        }

        if self.snapshot.prism_palette_ticks > 0 {
            self.snapshot.prism_palette_ticks -= 1;
        }
        if self.combo_age > 0 {
            self.combo_age -= 1;
            if self.combo_age == 0 {
                self.snapshot.combo = 0;
                self.snapshot.combo_half = false;
            }
        }
        self.sync_snapshot();
        events
    }

    pub fn encode_state(&self) -> [u8; STATE_SIZE] {
        let mut out = [0u8; STATE_SIZE];
        out[0..4].copy_from_slice(b"PBR3");
        put_u16(&mut out, 4, 1);
        put_u16(&mut out, 6, 224);
        out[16] = match self.snapshot.state {
            GameState::Title => 0,
            GameState::Playing => 1,
            GameState::StageClear => 2,
            GameState::Paused => 3,
            GameState::GameOver => 4,
        };
        out[17] = self.snapshot.wave.stage.min(u8::MAX as u16) as u8;
        out[18] = self.snapshot.wave.wave.clamp(1, 5);
        out[19] = self.snapshot.record.lives;
        put_u64(&mut out, 20, self.snapshot.tick);
        put_u32(&mut out, 28, self.snapshot.record.score);
        put_u32(&mut out, 32, self.snapshot.record.best_score);
        put_u16(&mut out, 36, self.snapshot.record.highest_cleared_stage);
        put_u16(&mut out, 38, self.snapshot.record.highest_cleared_wave);
        put_u32(&mut out, 40, self.snapshot.wave.seed);
        put_u32(&mut out, 44, self.rng);
        put_f32(&mut out, 48, self.snapshot.paddle.x);
        put_f32(&mut out, 52, self.snapshot.paddle.velocity);
        put_u16(
            &mut out,
            56,
            if self.orb_slots.iter().any(|orb| orb.caught) {
                self.catch_timer
            } else {
                self.launch_buffer
            },
        );
        put_u16(&mut out, 58, self.snapshot.combo);
        put_u16(&mut out, 60, self.snapshot.prism_palette_ticks);
        out[62] = self.snapshot.guardian.segments;
        out[63] = (self.previous_buttons & 0x07)
            | (state_code(self.paused_from) << 3)
            | (u8::from(self.attract) << 6)
            | (u8::from(self.pulse_available) << 7);
        let packed_presentation = ((self.combo_age.min(90) as u32) << 25)
            | (u32::from(self.snapshot.combo_half) << 24)
            | (self.presentation_rng & LOW_24);
        put_u32(&mut out, 64, packed_presentation);
        out[72..168].copy_from_slice(&self.cells);

        for (index, orb) in self.orb_slots.iter().enumerate() {
            let at = 168 + index * 24;
            out[at] = u8::from(orb.active);
            out[at + 1] = (u8::from(orb.attached))
                | (u8::from(orb.caught) << 1)
                | (u8::from(orb.split) << 2)
                | ((orb.grace_ticks.min(12) & 0x0f) << 3);
            let lifetime = if index == ORB_SLOTS - 1
                && (self.snapshot.state == GameState::StageClear
                    || (self.snapshot.state == GameState::Paused
                        && self.paused_from == GameState::StageClear))
            {
                self.clear_timer
            } else {
                orb.remaining_lifetime
            };
            put_u16(&mut out, at + 2, lifetime);
            put_f32(&mut out, at + 4, orb.x);
            put_f32(&mut out, at + 8, orb.y);
            put_f32(&mut out, at + 12, orb.vx);
            put_f32(&mut out, at + 16, orb.vy);
            put_f32(&mut out, at + 20, orb.spin);
        }
        let checksum = crc32(&out[16..240]);
        put_u32(&mut out, 8, checksum);
        out
    }

    pub fn decode_state(data: &[u8]) -> Result<Self, StateError> {
        if data.len() != STATE_SIZE {
            return Err(StateError::InvalidLength);
        }
        if &data[0..4] != b"PBR3"
            || get_u16(data, 4) != 1
            || get_u16(data, 6) != 224
            || data[12..16] != [0; 4]
            || data[68..72] != [0; 4]
        {
            return Err(StateError::InvalidHeader);
        }
        if get_u32(data, 8) != crc32(&data[16..240]) {
            return Err(StateError::InvalidChecksum);
        }
        let state = match data[16] {
            0 => GameState::Title,
            1 => GameState::Playing,
            2 => GameState::StageClear,
            3 => GameState::Paused,
            4 => GameState::GameOver,
            _ => return Err(StateError::InvalidPayload),
        };
        let stage = u16::from(data[17]);
        let wave = data[18];
        let lives = data[19];
        let tick = get_u64(data, 20);
        let score = get_u32(data, 28);
        let best_score = get_u32(data, 32);
        let highest_stage = get_u16(data, 36);
        let highest_wave = get_u16(data, 38);
        let seed = get_u32(data, 40);
        let rng = get_u32(data, 44);
        let paddle_x = get_f32(data, 48);
        let paddle_v = get_f32(data, 52);
        let action_timer = get_u16(data, 56);
        let combo = get_u16(data, 58);
        let prism_ticks = get_u16(data, 60);
        let guardian_segments = data[62];
        let control = data[63];
        let packed_presentation = get_u32(data, 64);
        let presentation_rng = packed_presentation & LOW_24;
        let combo_age = (packed_presentation >> 25) as u8;
        let combo_half = packed_presentation & (1 << 24) != 0;
        let saved_catch = (0..ORB_SLOTS).any(|index| data[169 + index * 24] & 0x02 != 0);

        if wave == 0
            || wave > 5
            || lives > 3
            || seed == 0
            || rng == 0
            || presentation_rng == 0
            || combo_age > 90
            || (control >> 3) & 0x07 > 2
            || action_timer > if saved_catch { 36 } else { 8 }
            || prism_ticks > 300
            || guardian_segments > 3
            || highest_wave > 5
            || !paddle_x.is_finite()
            || !(-PADDLE_LIMIT..=PADDLE_LIMIT).contains(&paddle_x)
            || !paddle_v.is_finite()
            || paddle_v.abs() > 0.220_01
        {
            return Err(StateError::InvalidPayload);
        }
        let mut cells = [0u8; CELLS];
        cells.copy_from_slice(&data[72..168]);
        if cells.iter().any(|cell| !valid_cell(*cell)) {
            return Err(StateError::InvalidPayload);
        }
        let mut orb_slots = [Orb::default(); ORB_SLOTS];
        for (index, orb) in orb_slots.iter_mut().enumerate() {
            let at = 168 + index * 24;
            let active = match data[at] {
                0 => false,
                1 => true,
                _ => return Err(StateError::InvalidPayload),
            };
            let flags = data[at + 1];
            if flags & 0x80 != 0 {
                return Err(StateError::InvalidPayload);
            }
            let attached = flags & 0x01 != 0;
            let caught = flags & 0x02 != 0;
            let split = flags & 0x04 != 0;
            let grace_ticks = (flags >> 3) & 0x0f;
            let lifetime = get_u16(data, at + 2);
            let x = get_f32(data, at + 4);
            let y = get_f32(data, at + 8);
            let vx = get_f32(data, at + 12);
            let vy = get_f32(data, at + 16);
            let spin = get_f32(data, at + 20);
            if grace_ticks > 12
                || (caught && !active)
                || (attached && !active)
                || (caught && attached)
                || (split && attached)
                || (split && lifetime > 480)
                || (!split && active && lifetime != 0)
                || !x.is_finite()
                || !y.is_finite()
                || !vx.is_finite()
                || !vy.is_finite()
                || !spin.is_finite()
                || x.abs() > COURT_HALF_WIDTH + 0.5
                || !(-10.5..=10.5).contains(&y)
                || vx.abs() > 0.320_01
                || vy.abs() > 0.320_01
                || vx * vx + vy * vy > 0.320_1 * 0.320_1
                || spin.abs() > 1.0
                || (active && !attached && !caught && vx == 0.0 && vy == 0.0)
            {
                return Err(StateError::InvalidPayload);
            }
            *orb = Orb {
                id: index as u32 + 1,
                active,
                attached,
                caught,
                split,
                grace_ticks,
                remaining_lifetime: lifetime,
                x: positive_zero(x),
                y: positive_zero(y),
                vx: positive_zero(vx),
                vy: positive_zero(vy),
                spin: positive_zero(spin),
            };
        }
        if orb_slots.iter().filter(|orb| orb.active).count() > ORB_SLOTS {
            return Err(StateError::InvalidPayload);
        }
        let paused_from = decode_state_code((control >> 3) & 0x07)?;
        if (state == GameState::StageClear
            || (state == GameState::Paused && paused_from == GameState::StageClear))
            && orb_slots[ORB_SLOTS - 1].remaining_lifetime > 90
        {
            return Err(StateError::InvalidPayload);
        }
        let mut game = Self {
            snapshot: GameplaySnapshot {
                state,
                paddle: Paddle {
                    x: positive_zero(paddle_x),
                    velocity: positive_zero(paddle_v),
                },
                orbs: Vec::with_capacity(ORB_SLOTS),
                bricks: Vec::with_capacity(CELLS),
                guardian: Guardian {
                    segments: guardian_segments,
                    ticks_until_sweep: 180 - (tick % 180) as u16,
                },
                wave: Wave { stage, wave, seed },
                record: RunRecord {
                    score,
                    best_score,
                    lives,
                    highest_cleared_stage: highest_stage,
                    highest_cleared_wave: highest_wave,
                },
                tick,
                combo,
                combo_multiplier: combo.min(8) as u8,
                combo_half,
                prism_palette_ticks: prism_ticks,
                attract: control & 0x40 != 0,
                stage_clear_ticks: 0,
                dynamic_camera: false,
                path_guide: false,
            },
            cells,
            orb_slots,
            rng,
            presentation_rng,
            combo_age,
            launch_buffer: if orb_slots.iter().any(|orb| orb.caught) {
                0
            } else {
                action_timer
            },
            catch_timer: if orb_slots.iter().any(|orb| orb.caught) {
                action_timer
            } else {
                0
            },
            clear_timer: if state == GameState::StageClear || paused_from == GameState::StageClear {
                orb_slots[2].remaining_lifetime
            } else {
                0
            },
            previous_buttons: control & 0x07,
            paused_from,
            attract: control & 0x40 != 0,
            pulse_available: control & 0x80 != 0,
            persistent: PersistentRecord {
                best_score,
                highest_cleared_stage: highest_stage,
                highest_cleared_wave: highest_wave.min(u8::MAX as u16) as u8,
            },
            persistence_dirty: false,
        };
        game.sync_snapshot();
        Ok(game)
    }

    /// The fixed-seed demonstration uses the exact player-input and physics path.
    pub fn step_qa_bot(&mut self) -> Vec<GameEvent> {
        let input = self.bot_input();
        if self.snapshot.state == GameState::Title && self.snapshot.tick < 180 {
            self.snapshot.tick = 179;
        }
        self.step(input)
    }

    fn move_paddle(&mut self, direction: f32, precision: bool) {
        let speed = if precision { 0.10 } else { 0.22 };
        let delta = direction.clamp(-1.0, 1.0) * speed;
        let previous = self.snapshot.paddle.x;
        self.snapshot.paddle.x = (previous + delta).clamp(-PADDLE_LIMIT, PADDLE_LIMIT);
        self.snapshot.paddle.velocity = self.snapshot.paddle.x - previous;
    }

    fn run_play_tick(&mut self, launch: bool, action_held: bool, events: &mut Vec<GameEvent>) {
        if launch {
            if let Some(index) = self
                .orb_slots
                .iter()
                .position(|orb| orb.active && orb.attached)
            {
                let speed = self.ball_speed();
                let angle = if self.attract {
                    let orb = self.orb_slots[index];
                    let (target_x, target_y) = self.target_core().unwrap_or((orb.x + 5.0, 4.0));
                    let target = ((target_x - orb.x) / (target_y - orb.y).max(1.0))
                        .atan()
                        .clamp(-70.0_f32.to_radians(), 70.0_f32.to_radians());
                    let sign = if target < 0.0 { -1.0 } else { 1.0 };
                    sign * target.abs().max(35.0_f32.to_radians())
                } else {
                    38.0_f32.to_radians()
                };
                let orb = &mut self.orb_slots[index];
                orb.attached = false;
                orb.grace_ticks = 12;
                orb.vx = speed * angle.sin();
                orb.vy = speed * angle.cos();
                events.push(event(GameEventKind::Launch, orb.id, [orb.x, orb.y], 0));
            } else if !self.attract {
                if let Some(index) = self.orb_slots.iter().position(|orb| {
                    orb.active && !orb.caught && self.time_to_paddle(orb).is_some_and(|t| t <= 10.0)
                }) {
                    let predicted = self.predict_paddle_x(&self.orb_slots[index]);
                    if self.pulse_available && (predicted - self.snapshot.paddle.x).abs() <= 0.65 {
                        let orb = &mut self.orb_slots[index];
                        orb.caught = true;
                        orb.vx = 0.0;
                        orb.vy = 0.0;
                        self.pulse_available = false;
                        self.catch_timer = 36;
                        if self.combo_age == 0 {
                            self.snapshot.combo = 0;
                            self.snapshot.combo_half = false;
                        }
                        if self.snapshot.combo_half {
                            self.snapshot.combo = self.snapshot.combo.saturating_add(1);
                            self.snapshot.combo_half = false;
                        } else {
                            self.snapshot.combo_half = true;
                        }
                        self.combo_age = 90;
                        events.push(event(
                            GameEventKind::PulseCatch,
                            orb.id,
                            [orb.x, orb.y],
                            self.snapshot.combo as u32,
                        ));
                    }
                }
            }
        }
        for index in 0..ORB_SLOTS {
            if !self.orb_slots[index].active {
                continue;
            }
            if self.orb_slots[index].caught {
                if self.catch_timer > 0 {
                    self.catch_timer -= 1;
                }
                if !action_held || self.catch_timer == 0 {
                    let current = self.orb_slots[index];
                    let (vx, vy) = self.launch_vector(
                        current.x - self.snapshot.paddle.x,
                        self.snapshot.paddle.velocity,
                        self.ball_speed(),
                    );
                    let orb = &mut self.orb_slots[index];
                    orb.caught = false;
                    orb.vx = vx;
                    orb.vy = vy;
                    events.push(event(
                        GameEventKind::PulseRelease,
                        orb.id,
                        [orb.x, orb.y],
                        0,
                    ));
                }
                continue;
            }
            if self.orb_slots[index].attached {
                self.orb_slots[index].x = self.snapshot.paddle.x;
                self.orb_slots[index].y = PADDLE_Y + PADDLE_HALF_DEPTH + BALL_RADIUS + 0.02;
                continue;
            }
            if self.orb_slots[index].split && self.orb_slots[index].remaining_lifetime > 0 {
                self.orb_slots[index].remaining_lifetime -= 1;
                if self.orb_slots[index].remaining_lifetime == 0 {
                    let survivor = self
                        .orb_slots
                        .iter()
                        .filter(|orb| orb.active)
                        .map(|orb| orb.id)
                        .min()
                        .unwrap_or(self.orb_slots[index].id);
                    if self.orb_slots[index].id == survivor {
                        self.orb_slots[index].split = false;
                    } else {
                        self.orb_slots[index].active = false;
                        continue;
                    }
                }
            }
            if self.orb_slots[index].grace_ticks > 0 {
                self.orb_slots[index].grace_ticks -= 1;
            }
            self.move_orb(index, events);
        }
        self.rebuild_orb_slots();
        if self.snapshot.state == GameState::Playing && self.cells.iter().all(|cell| *cell == 0) {
            self.clear_wave(events);
        }
    }

    fn move_orb(&mut self, index: usize, events: &mut Vec<GameEvent>) {
        let mut remaining = 1.0_f32;
        let mut collision_guard = 0;
        while remaining > 0.0001 && collision_guard < 4 {
            collision_guard += 1;
            let orb = self.orb_slots[index];
            let mut best: Option<Hit> = None;
            self.consider_wall_hit(&orb, remaining, &mut best);
            self.consider_paddle_hit(&orb, remaining, &mut best);
            for cell in 0..CELLS {
                if self.cells[cell] == 0 {
                    continue;
                }
                let bounds = cell_bounds(cell);
                if let Some((time, normal)) = swept_circle_aabb(
                    [orb.x, orb.y],
                    [orb.vx, orb.vy],
                    remaining,
                    [bounds.0, bounds.1],
                    [bounds.2, bounds.3],
                ) {
                    let hit = Hit {
                        time,
                        normal,
                        cell: Some(cell),
                        paddle: false,
                        wall: false,
                    };
                    if better_hit(best, hit) {
                        best = Some(hit);
                    }
                }
            }
            let Some(hit) = best else {
                let mut orb = self.orb_slots[index];
                orb.x += orb.vx * remaining;
                orb.y += orb.vy * remaining;
                self.orb_slots[index] = orb;
                break;
            };
            let mut orb = self.orb_slots[index];
            orb.x += orb.vx * hit.time;
            orb.y += orb.vy * hit.time;
            remaining *= 1.0 - hit.time;
            if hit.wall {
                if hit.normal[0] != 0.0 {
                    orb.vx = -orb.vx;
                    orb.x += hit.normal[0] * 0.01;
                }
                if hit.normal[1] != 0.0 {
                    orb.vy = -orb.vy;
                    orb.y += hit.normal[1] * 0.01;
                }
                events.push(event(GameEventKind::WallHit, orb.id, [orb.x, orb.y], 0));
            } else if hit.paddle {
                let offset =
                    ((orb.x - self.snapshot.paddle.x) / PADDLE_HALF_WIDTH).clamp(-1.0, 1.0);
                let speed = ((orb.vx * orb.vx + orb.vy * orb.vy).sqrt() + 0.004).min(0.32);
                let (vx, vy) = self.launch_vector(offset, self.snapshot.paddle.velocity, speed);
                orb.vx = vx;
                orb.vy = vy;
                orb.spin = (offset * 0.7 + self.snapshot.paddle.velocity * 2.0).clamp(-1.0, 1.0);
                orb.y += 0.01;
                events.push(event(
                    GameEventKind::PaddleHit,
                    orb.id,
                    [orb.x, orb.y],
                    (offset.abs() * 1000.0) as u32
                        + if self.snapshot.paddle.velocity.abs() > 0.02 {
                            1001
                        } else {
                            0
                        },
                ));
            } else if let Some(cell) = hit.cell {
                let is_core = self.cells[cell] & 0x80 != 0;
                let hp = self.cells[cell] & 0x7f;
                self.cells[cell] = if hp <= 1 {
                    0
                } else {
                    (self.cells[cell] & 0x80) | (hp - 1)
                };
                let position = [orb.x, orb.y];
                self.orb_slots[index] = orb;
                let combo = self.score_target(is_core, orb.split);
                let kind = if is_core {
                    self.snapshot.prism_palette_ticks = 300;
                    self.split_orbs(index, events);
                    orb = self.orb_slots[index];
                    GameEventKind::PrismHit
                } else {
                    GameEventKind::BrickHit
                };
                events.push(event(kind, cell as u32, position, combo as u32));
                if combo >= 4 && combo % 4 == 0 {
                    events.push(event(
                        GameEventKind::Combo,
                        cell as u32,
                        position,
                        combo as u32,
                    ));
                }
                if is_core && self.snapshot.wave.wave == 5 && self.cells[cell] == 0 {
                    self.snapshot.guardian.segments =
                        self.snapshot.guardian.segments.saturating_sub(1);
                    events.push(event(
                        GameEventKind::GuardianBreak,
                        cell as u32,
                        position,
                        self.snapshot.guardian.segments as u32,
                    ));
                }
                reflect(&mut orb.vx, &mut orb.vy, hit.normal);
                orb.x += hit.normal[0] * 0.01;
                orb.y += hit.normal[1] * 0.01;
            }
            self.orb_slots[index] = orb;
            if remaining > 0.0 && hit.time < 0.0001 {
                remaining = (remaining - 0.001).max(0.0);
            }
        }
        if self.orb_slots[index].y < DRAIN_Y && self.orb_slots[index].grace_ticks == 0 {
            let lost = self.orb_slots[index];
            self.orb_slots[index].active = false;
            if !self.orb_slots.iter().any(|orb| orb.active) {
                self.lose_life(lost, events);
                return;
            }
        }
        let orb = &mut self.orb_slots[index];
        orb.vx += orb.spin * 0.0007;
        orb.spin *= 0.992;
        let magnitude = (orb.vx * orb.vx + orb.vy * orb.vy).sqrt();
        if magnitude > 0.32 {
            let scale = 0.32 / magnitude;
            orb.vx *= scale;
            orb.vy *= scale;
        }
    }

    fn consider_wall_hit(&self, orb: &Orb, remaining: f32, best: &mut Option<Hit>) {
        let left = -COURT_HALF_WIDTH + BALL_RADIUS;
        let right = COURT_HALF_WIDTH - BALL_RADIUS;
        if orb.vx < 0.0 {
            let time = (left - orb.x) / orb.vx;
            if time >= 0.0 && time <= remaining {
                let hit = Hit {
                    time,
                    normal: [1.0, 0.0],
                    cell: None,
                    paddle: false,
                    wall: true,
                };
                if better_hit(*best, hit) {
                    *best = Some(hit);
                }
            }
        } else if orb.vx > 0.0 {
            let time = (right - orb.x) / orb.vx;
            if time >= 0.0 && time <= remaining {
                let hit = Hit {
                    time,
                    normal: [-1.0, 0.0],
                    cell: None,
                    paddle: false,
                    wall: true,
                };
                if better_hit(*best, hit) {
                    *best = Some(hit);
                }
            }
        }
        let ceiling = 10.0 - BALL_RADIUS;
        if orb.vy > 0.0 {
            let time = (ceiling - orb.y) / orb.vy;
            if time >= 0.0 && time <= remaining {
                let hit = Hit {
                    time,
                    normal: [0.0, -1.0],
                    cell: None,
                    paddle: false,
                    wall: true,
                };
                if better_hit(*best, hit) {
                    *best = Some(hit);
                }
            }
        }
    }

    fn consider_paddle_hit(&self, orb: &Orb, remaining: f32, best: &mut Option<Hit>) {
        if orb.vy >= 0.0 || orb.y < PADDLE_Y {
            return;
        }
        let bounds = [
            self.snapshot.paddle.x - PADDLE_HALF_WIDTH,
            PADDLE_Y - PADDLE_HALF_DEPTH,
            self.snapshot.paddle.x + PADDLE_HALF_WIDTH,
            PADDLE_Y + PADDLE_HALF_DEPTH,
        ];
        if let Some((time, normal)) = swept_circle_aabb(
            [orb.x, orb.y],
            [orb.vx, orb.vy],
            remaining,
            [bounds[0], bounds[1]],
            [bounds[2], bounds[3]],
        ) {
            if normal[1] > 0.0 {
                let hit = Hit {
                    time,
                    normal,
                    cell: None,
                    paddle: true,
                    wall: false,
                };
                if better_hit(*best, hit) {
                    *best = Some(hit);
                }
            }
        }
    }

    fn launch_vector(&self, offset: f32, paddle_velocity: f32, speed: f32) -> (f32, f32) {
        let english = (paddle_velocity / 0.22).clamp(-1.0, 1.0) * 14.0_f32.to_radians();
        let angle = (offset.clamp(-1.0, 1.0) * 55.0_f32.to_radians() + english)
            .clamp(-70.0_f32.to_radians(), 70.0_f32.to_radians());
        (speed * angle.sin(), speed * angle.cos())
    }

    fn ball_speed(&self) -> f32 {
        let wave_index = self
            .snapshot
            .wave
            .stage
            .saturating_mul(5)
            .saturating_add(u16::from(self.snapshot.wave.wave.saturating_sub(1)));
        (0.18 + 0.015 * f32::from(wave_index)).min(0.32)
    }

    fn score_target(&mut self, prism: bool, split_orb: bool) -> u16 {
        if self.combo_age == 0 {
            self.snapshot.combo = 0;
            self.snapshot.combo_half = false;
        }
        self.snapshot.combo = self.snapshot.combo.saturating_add(1);
        self.combo_age = 90;
        let multiplier = self.snapshot.combo.min(8);
        let combo_bonus = 25 * u32::from(multiplier)
            + if self.snapshot.combo_half && multiplier < 8 {
                12
            } else {
                0
            };
        self.snapshot.record.score = self
            .snapshot
            .record
            .score
            .saturating_add(if prism { 30 } else { 10 })
            .saturating_add(if split_orb && !prism { 40 } else { 0 })
            .saturating_add(combo_bonus);
        if !self.attract && self.snapshot.record.score > self.snapshot.record.best_score {
            self.snapshot.record.best_score = self.snapshot.record.score;
            self.persistent.best_score = self.snapshot.record.best_score;
            self.persistence_dirty = true;
        }
        self.snapshot.combo
    }

    fn split_orbs(&mut self, source: usize, events: &mut Vec<GameEvent>) {
        let active = self.orb_slots.iter().filter(|orb| orb.active).count();
        let needed = ORB_SLOTS.saturating_sub(active).min(2);
        let original = self.orb_slots[source];
        for orb in self
            .orb_slots
            .iter_mut()
            .filter(|orb| orb.active && orb.split)
        {
            orb.remaining_lifetime = 480;
        }
        for offset in 0..needed {
            if let Some(slot) = self.orb_slots.iter().position(|orb| !orb.active) {
                let direction = if offset == 0 { -1.0 } else { 1.0 };
                let mut orb = original;
                orb.id = slot as u32 + 1;
                orb.active = true;
                orb.attached = false;
                orb.caught = false;
                orb.split = true;
                orb.remaining_lifetime = 480;
                let angle: f32 = direction * 0.32;
                let cosine = angle.cos();
                let sine = angle.sin();
                orb.vx = original.vx * cosine - original.vy * sine;
                orb.vy = original.vx * sine + original.vy * cosine;
                self.orb_slots[slot] = orb;
                events.push(event(
                    GameEventKind::OrbSplit,
                    orb.id,
                    [orb.x, orb.y],
                    orb.remaining_lifetime as u32,
                ));
            }
        }
        self.orb_slots[source].split = true;
        self.orb_slots[source].remaining_lifetime = 480;
    }

    fn lose_life(&mut self, lost: Orb, events: &mut Vec<GameEvent>) {
        self.snapshot.record.lives = self.snapshot.record.lives.saturating_sub(1);
        self.snapshot.combo = 0;
        self.snapshot.combo_half = false;
        self.combo_age = 0;
        events.push(event(
            GameEventKind::LifeLost,
            lost.id,
            [lost.x, lost.y],
            self.snapshot.record.lives as u32,
        ));
        if self.snapshot.record.lives == 0 {
            self.snapshot.state = GameState::GameOver;
            self.commit_progress();
            events.push(event(
                GameEventKind::GameOver,
                0,
                [self.snapshot.paddle.x, PADDLE_Y],
                self.snapshot.record.score,
            ));
        } else {
            self.spawn_attached_orb();
        }
    }

    fn clear_wave(&mut self, events: &mut Vec<GameEvent>) {
        if self.snapshot.state != GameState::Playing {
            return;
        }
        self.snapshot.state = GameState::StageClear;
        self.clear_timer = 90;
        self.snapshot.record.score = self.snapshot.record.score.saturating_add(
            500u32.saturating_add(25u32.saturating_mul(self.snapshot.record.lives as u32)),
        );
        if !self.attract && self.snapshot.record.score > self.snapshot.record.best_score {
            self.snapshot.record.best_score = self.snapshot.record.score;
        }
        self.snapshot.record.highest_cleared_stage = self.snapshot.wave.stage;
        self.snapshot.record.highest_cleared_wave = self.snapshot.wave.wave as u16;
        self.commit_progress();
        self.orb_slots = [Orb::default(); ORB_SLOTS];
        events.push(event(
            GameEventKind::WaveCleared,
            0,
            [0.0, 0.0],
            self.snapshot.wave.wave as u32,
        ));
        if self.snapshot.wave.wave == 5 {
            events.push(event(
                GameEventKind::StageCleared,
                0,
                [0.0, 0.0],
                self.snapshot.wave.stage as u32,
            ));
        }
    }

    fn advance_wave(&mut self, events: &mut Vec<GameEvent>) {
        self.clear_timer = 0;
        if self.snapshot.wave.wave == 5 {
            self.snapshot.wave.stage = self
                .snapshot
                .wave
                .stage
                .saturating_add(1)
                .min(u8::MAX as u16);
            self.snapshot.wave.wave = 1;
        } else {
            self.snapshot.wave.wave += 1;
        }
        self.generate_wave();
        self.spawn_attached_orb();
        self.pulse_available = true;
        self.snapshot.state = GameState::Playing;
        events.push(event(
            GameEventKind::Launch,
            0,
            [self.snapshot.paddle.x, PADDLE_Y],
            self.snapshot.wave.wave as u32,
        ));
    }

    fn start_run(&mut self, attract: bool) {
        let seed = self.snapshot.wave.seed;
        let persistent = self.persistent;
        let previous_buttons = self.previous_buttons;
        *self = Self::with_seed(seed).with_persistent_record(persistent);
        self.snapshot.tick = 0;
        self.previous_buttons = previous_buttons;
        self.snapshot.state = GameState::Playing;
        self.attract = attract;
        self.snapshot.record.lives = 3;
        self.generate_wave();
        self.spawn_attached_orb();
    }

    fn begin_attract(&mut self) {
        if self.attract && self.snapshot.state == GameState::Title {
            return;
        }
        self.start_run(true);
        self.snapshot.state = GameState::Title;
        self.attract = true;
    }

    fn leave_attract(&mut self) {
        let seed = self.snapshot.wave.seed;
        let persistent = self.persistent;
        let tick = self.snapshot.tick;
        let previous_buttons = self.previous_buttons;
        *self = Self::with_seed(seed).with_persistent_record(persistent);
        self.snapshot.tick = tick;
        self.previous_buttons = previous_buttons;
        self.attract = false;
        self.snapshot.state = GameState::Playing;
        self.snapshot.record.lives = 3;
        self.generate_wave();
        self.spawn_attached_orb();
    }

    fn generate_wave(&mut self) {
        self.cells = [0; CELLS];
        let wave = self.snapshot.wave.wave.clamp(1, 5);
        let density = 20 + usize::from(wave) * 11;
        let mut rng = mix_seed(self.snapshot.wave.seed, self.snapshot.wave.stage, wave);
        for cell in 0..CELLS {
            let roll = next_random(&mut rng) % 100;
            if roll < density as u32 {
                self.cells[cell] = if roll % 13 == 0 { 2 } else { 1 };
            }
        }
        let core_index = (next_random(&mut rng) as usize) % CELLS;
        self.cells[core_index] = 0x83;
        if wave == 5 {
            self.cells[core_index] = 0x81;
            let second = (core_index + 1 + (next_random(&mut rng) as usize % 11)) % CELLS;
            let third = (core_index + 13 + (next_random(&mut rng) as usize % 17)) % CELLS;
            self.cells[second] = 0x81;
            self.cells[third] = 0x81;
            self.snapshot.guardian.segments = 3;
        } else {
            self.snapshot.guardian.segments = 0;
        }
        // Ensure even sparse procedural waves have a readable opening row and core.
        for col in 3..9 {
            let index = col;
            if self.cells[index] == 0 {
                self.cells[index] = 1;
            }
        }
        self.rng = nonzero(rng ^ 0x9e37_79b9);
    }

    fn spawn_attached_orb(&mut self) {
        self.orb_slots = [Orb::default(); ORB_SLOTS];
        self.orb_slots[0] = Orb {
            id: 1,
            active: true,
            attached: true,
            grace_ticks: 0,
            x: self.snapshot.paddle.x,
            y: PADDLE_Y + PADDLE_HALF_DEPTH + BALL_RADIUS + 0.02,
            ..Orb::default()
        };
    }

    fn rebuild_orb_slots(&mut self) {
        let mut compact = [Orb::default(); ORB_SLOTS];
        for orb in self.orb_slots.iter().copied().filter(|orb| orb.active) {
            let index = (orb.id as usize).saturating_sub(1).min(ORB_SLOTS - 1);
            compact[index] = orb;
        }
        self.orb_slots = compact;
    }

    fn bot_input(&mut self) -> InputFrame {
        let mut target_x = self.snapshot.paddle.x;
        let active = self
            .orb_slots
            .iter()
            .filter(|orb| orb.active && !orb.attached && !orb.caught);
        let mut incoming = None;
        for orb in active {
            if let Some(time) = self.time_to_paddle(orb) {
                if time >= 0.0 && incoming.is_none_or(|(best, _): (f32, Orb)| time < best) {
                    incoming = Some((time, *orb));
                }
            }
        }
        if let Some((time, orb)) = incoming {
            let intercept = (orb.x + orb.vx * time).clamp(-PADDLE_LIMIT, PADDLE_LIMIT);
            let (desired_x, desired_y) = self.target_core().unwrap_or((intercept, 4.0));
            let angle = ((desired_x - intercept) / (desired_y - PADDLE_Y).max(1.0))
                .atan()
                .clamp(-55.0_f32.to_radians(), 55.0_f32.to_radians());
            let offset = (angle / 55.0_f32.to_radians()).clamp(-1.0, 1.0);
            target_x = (intercept - offset * PADDLE_HALF_WIDTH).clamp(-PADDLE_LIMIT, PADDLE_LIMIT);
        }
        let move_x = ((target_x - self.snapshot.paddle.x) / 0.22).clamp(-1.0, 1.0);
        let launch = self.orb_slots.iter().any(|orb| orb.active && orb.attached)
            || self
                .orb_slots
                .iter()
                .any(|orb| orb.active && self.time_to_paddle(orb).is_some_and(|time| time <= 10.0));
        InputFrame {
            move_x,
            launch,
            launch_held: false,
            qa_bot: true,
            ..InputFrame::default()
        }
    }

    fn target_core(&self) -> Option<(f32, f32)> {
        self.cells
            .iter()
            .enumerate()
            .find(|(_, cell)| **cell & 0x80 != 0)
            .map(|(i, _)| cell_center(i))
    }

    fn time_to_paddle(&self, orb: &Orb) -> Option<f32> {
        if orb.vy >= 0.0 {
            None
        } else {
            let y = PADDLE_Y + PADDLE_HALF_DEPTH + BALL_RADIUS;
            let time = (y - orb.y) / orb.vy;
            (time >= 0.0).then_some(time)
        }
    }

    fn predict_paddle_x(&self, orb: &Orb) -> f32 {
        self.time_to_paddle(orb)
            .map(|time| (orb.x + orb.vx * time).clamp(-PADDLE_LIMIT, PADDLE_LIMIT))
            .unwrap_or(orb.x)
    }

    fn commit_progress(&mut self) {
        let current = PersistentRecord {
            best_score: self.snapshot.record.best_score,
            highest_cleared_stage: self.snapshot.record.highest_cleared_stage,
            highest_cleared_wave: self
                .snapshot
                .record
                .highest_cleared_wave
                .min(u8::MAX as u16) as u8,
        };
        if !self.attract && current != self.persistent {
            self.persistent = current;
            self.persistence_dirty = true;
        }
    }

    fn sync_snapshot(&mut self) {
        self.snapshot.orbs.clear();
        self.snapshot
            .orbs
            .extend(self.orb_slots.iter().copied().filter(|orb| orb.active));
        self.snapshot.bricks.clear();
        self.snapshot
            .bricks
            .extend(self.cells.iter().enumerate().filter_map(|(id, cell)| {
                (*cell != 0).then_some(Brick {
                    id: id as u16,
                    hit_points: *cell & 0x7f,
                    prism_core: *cell & 0x80 != 0,
                })
            }));
        self.snapshot.guardian.ticks_until_sweep = 180 - (self.snapshot.tick % 180) as u16;
        self.snapshot.attract = self.attract;
        self.snapshot.stage_clear_ticks = self.clear_timer;
        self.snapshot.combo_multiplier = self.snapshot.combo.min(8) as u8;
        self.snapshot.record.best_score = self
            .snapshot
            .record
            .best_score
            .max(self.persistent.best_score);
        self.snapshot.record.highest_cleared_stage = self
            .snapshot
            .record
            .highest_cleared_stage
            .max(self.persistent.highest_cleared_stage);
        self.snapshot.record.highest_cleared_wave = self
            .snapshot
            .record
            .highest_cleared_wave
            .max(u16::from(self.persistent.highest_cleared_wave));
    }
}

// Kept as a field outside the snapshot because it is an input buffer, not display state.
fn event(kind: GameEventKind, entity_id: u32, position: [f32; 2], value: u32) -> GameEvent {
    GameEvent {
        kind,
        entity_id,
        position,
        value,
    }
}

fn valid_cell(cell: u8) -> bool {
    matches!(cell, 0..=3 | 0x81..=0x83)
}

fn cell_center(index: usize) -> (f32, f32) {
    let col = index % 12;
    let row = index / 12;
    (-7.15 + col as f32 * 1.3, 1.0 + row as f32 * 0.9)
}

fn cell_bounds(index: usize) -> (f32, f32, f32, f32) {
    let (x, y) = cell_center(index);
    (x - 0.57, y - 0.32, x + 0.57, y + 0.32)
}

fn swept_circle_aabb(
    origin: [f32; 2],
    velocity: [f32; 2],
    max_time: f32,
    min: [f32; 2],
    max: [f32; 2],
) -> Option<(f32, [f32; 2])> {
    let end = [
        origin[0] + velocity[0] * max_time,
        origin[1] + velocity[1] * max_time,
    ];
    if origin[0].min(end[0]) > max[0] + BALL_RADIUS
        || origin[0].max(end[0]) < min[0] - BALL_RADIUS
        || origin[1].min(end[1]) > max[1] + BALL_RADIUS
        || origin[1].max(end[1]) < min[1] - BALL_RADIUS
    {
        return None;
    }

    let closest = [
        origin[0].clamp(min[0], max[0]),
        origin[1].clamp(min[1], max[1]),
    ];
    let offset = [origin[0] - closest[0], origin[1] - closest[1]];
    let distance_squared = offset[0] * offset[0] + offset[1] * offset[1];
    if distance_squared <= BALL_RADIUS * BALL_RADIUS {
        let normal = if distance_squared > f32::EPSILON {
            let inverse_distance = distance_squared.sqrt().recip();
            [offset[0] * inverse_distance, offset[1] * inverse_distance]
        } else {
            let distances = [
                (origin[0] - min[0], [-1.0, 0.0]),
                (max[0] - origin[0], [1.0, 0.0]),
                (origin[1] - min[1], [0.0, -1.0]),
                (max[1] - origin[1], [0.0, 1.0]),
            ];
            distances
                .into_iter()
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or([0.0, 1.0], |entry| entry.1)
        };
        if velocity[0] * normal[0] + velocity[1] * normal[1] < 0.0 {
            return Some((0.0, normal));
        }
    }

    let mut best = None;
    let corners = [
        ([min[0], min[1]], -1.0, -1.0),
        ([min[0], max[1]], -1.0, 1.0),
        ([max[0], min[1]], 1.0, -1.0),
        ([max[0], max[1]], 1.0, 1.0),
    ];
    let velocity_squared = velocity[0] * velocity[0] + velocity[1] * velocity[1];
    if velocity_squared > f32::EPSILON {
        for (corner, side_x, side_y) in corners {
            let relative = [origin[0] - corner[0], origin[1] - corner[1]];
            let projection = relative[0] * velocity[0] + relative[1] * velocity[1];
            let constant =
                relative[0] * relative[0] + relative[1] * relative[1] - BALL_RADIUS * BALL_RADIUS;
            let discriminant = projection * projection - velocity_squared * constant;
            if discriminant < 0.0 {
                continue;
            }
            let time = (-projection - discriminant.sqrt()) / velocity_squared;
            if time < 0.0 || time > max_time {
                continue;
            }
            let point = [
                origin[0] + velocity[0] * time,
                origin[1] + velocity[1] * time,
            ];
            let in_corner_region =
                (side_x < 0.0 && point[0] <= min[0]) || (side_x > 0.0 && point[0] >= max[0]);
            let in_corner_region = in_corner_region
                && ((side_y < 0.0 && point[1] <= min[1]) || (side_y > 0.0 && point[1] >= max[1]));
            if !in_corner_region {
                continue;
            }
            let delta = [point[0] - corner[0], point[1] - corner[1]];
            let inverse_distance = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt().recip();
            let normal = [delta[0] * inverse_distance, delta[1] * inverse_distance];
            if velocity[0] * normal[0] + velocity[1] * normal[1] < 0.0 {
                consider_circle_hit(&mut best, time, normal, max_time);
            }
        }
    }

    if velocity[0] > 0.0 {
        let time = (min[0] - BALL_RADIUS - origin[0]) / velocity[0];
        if time >= 0.0 {
            let y = origin[1] + velocity[1] * time;
            if y >= min[1] && y <= max[1] {
                consider_circle_hit(&mut best, time, [-1.0, 0.0], max_time);
            }
        }
    } else if velocity[0] < 0.0 {
        let time = (max[0] + BALL_RADIUS - origin[0]) / velocity[0];
        if time >= 0.0 {
            let y = origin[1] + velocity[1] * time;
            if y >= min[1] && y <= max[1] {
                consider_circle_hit(&mut best, time, [1.0, 0.0], max_time);
            }
        }
    }
    if velocity[1] > 0.0 {
        let time = (min[1] - BALL_RADIUS - origin[1]) / velocity[1];
        if time >= 0.0 {
            let x = origin[0] + velocity[0] * time;
            if x >= min[0] && x <= max[0] {
                consider_circle_hit(&mut best, time, [0.0, -1.0], max_time);
            }
        }
    } else if velocity[1] < 0.0 {
        let time = (max[1] + BALL_RADIUS - origin[1]) / velocity[1];
        if time >= 0.0 {
            let x = origin[0] + velocity[0] * time;
            if x >= min[0] && x <= max[0] {
                consider_circle_hit(&mut best, time, [0.0, 1.0], max_time);
            }
        }
    }
    best
}

fn consider_circle_hit(
    best: &mut Option<(f32, [f32; 2])>,
    time: f32,
    normal: [f32; 2],
    max_time: f32,
) {
    if time <= max_time && best.is_none_or(|(best_time, _)| time < best_time - 0.000_001) {
        *best = Some((time, normal));
    }
}

fn better_hit(current: Option<Hit>, candidate: Hit) -> bool {
    current.is_none_or(|hit| {
        candidate.time < hit.time - 0.000_001
            || ((candidate.time - hit.time).abs() <= 0.000_001
                && candidate.cell.unwrap_or(usize::MAX) < hit.cell.unwrap_or(usize::MAX))
    })
}

fn reflect(vx: &mut f32, vy: &mut f32, normal: [f32; 2]) {
    let dot = *vx * normal[0] + *vy * normal[1];
    if dot < 0.0 {
        *vx -= 2.0 * dot * normal[0];
        *vy -= 2.0 * dot * normal[1];
    }
}

fn mix_seed(seed: u32, stage: u16, wave: u8) -> u32 {
    nonzero(
        seed ^ u32::from(stage).wrapping_mul(0x9e37_79b9)
            ^ u32::from(wave).wrapping_mul(0x85eb_ca6b),
    )
}

fn next_random(state: &mut u32) -> u32 {
    let mut x = nonzero(*state);
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = nonzero(x);
    *state
}

fn nonzero(value: u32) -> u32 {
    if value == 0 { 1 } else { value }
}

fn positive_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn state_code(state: GameState) -> u8 {
    match state {
        GameState::Title => 0,
        GameState::Playing => 1,
        GameState::StageClear => 2,
        GameState::Paused => 3,
        GameState::GameOver => 4,
    }
}

fn decode_state_code(code: u8) -> Result<GameState, StateError> {
    match code {
        1 => Ok(GameState::Playing),
        2 => Ok(GameState::StageClear),
        _ => Err(StateError::InvalidPayload),
    }
}

fn encode_persistent(record: PersistentRecord) -> [u8; 32] {
    let mut out = [0u8; 32];
    out[..4].copy_from_slice(b"PBRB");
    put_u16(&mut out, 4, 1);
    put_u16(&mut out, 6, 32);
    put_u32(&mut out, 8, record.best_score);
    put_u16(&mut out, 12, record.highest_cleared_stage);
    out[14] = record.highest_cleared_wave.min(5);
    let checksum = crc32(&out[..24]);
    put_u32(&mut out, 24, checksum);
    out
}

pub fn decode_persistent(data: &[u8]) -> PersistentRecord {
    if data.len() != 32
        || &data[..4] != b"PBRB"
        || get_u16(data, 4) != 1
        || get_u16(data, 6) != 32
        || data[15] != 0
        || data[16..24] != [0; 8]
        || data[28..32] != [0; 4]
        || get_u32(data, 24) != crc32(&data[..24])
        || data[14] > 5
    {
        return PersistentRecord::default();
    }
    PersistentRecord {
        best_score: get_u32(data, 8),
        highest_cleared_stage: get_u16(data, 12),
        highest_cleared_wave: data[14],
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

fn put_u16(out: &mut [u8], at: usize, value: u16) {
    out[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(out: &mut [u8], at: usize, value: u64) {
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

fn put_f32(out: &mut [u8], at: usize, value: f32) {
    put_u32(out, at, positive_zero(value).to_bits());
}

fn get_u16(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

fn get_u32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

fn get_u64(data: &[u8], at: usize) -> u64 {
    u64::from_le_bytes([
        data[at],
        data[at + 1],
        data[at + 2],
        data[at + 3],
        data[at + 4],
        data[at + 5],
        data[at + 6],
        data[at + 7],
    ])
}

fn get_f32(data: &[u8], at: usize) -> f32 {
    f32::from_bits(get_u32(data, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Gameplay {
        let mut game = Gameplay::with_seed(BASE_SEED);
        game.start_run(false);
        game
    }

    #[test]
    fn swept_circle_collision_reflects_from_aabb_face() {
        let (time, normal) =
            swept_circle_aabb([0.0, 0.0], [1.0, 0.0], 1.0, [0.5, -1.0], [0.8, 1.0]).unwrap();
        assert!((time - 0.28).abs() < 0.0001);
        assert_eq!(normal, [-1.0, 0.0]);
        let mut vx = 1.0;
        let mut vy = 0.0;
        reflect(&mut vx, &mut vy, normal);
        assert_eq!((vx, vy), (-1.0, 0.0));
    }

    #[test]
    fn swept_circle_rejects_square_corner_false_positive_and_hits_round_corner() {
        let bounds = [0.0, 0.0];
        let max = [1.0, 1.0];
        assert_eq!(
            swept_circle_aabb([-1.0, -1.0], [1.0, 1.0], 0.8, bounds, max),
            None
        );
        let (time, normal) = swept_circle_aabb([-1.0, -1.0], [1.0, 1.0], 1.0, bounds, max).unwrap();
        assert!((time - (1.0 - BALL_RADIUS / 2.0_f32.sqrt())).abs() < 0.0001);
        assert!((normal[0] + 2.0_f32.sqrt().recip()).abs() < 0.0001);
        assert!((normal[1] + 2.0_f32.sqrt().recip()).abs() < 0.0001);
    }

    #[test]
    fn paused_frames_freeze_tick_and_guardian_timing() {
        let mut game = playing();
        game.snapshot.wave.wave = 5;
        game.snapshot.tick = 177;
        game.sync_snapshot();
        game.step(InputFrame {
            held_buttons: 2,
            ..InputFrame::default()
        });
        assert_eq!(game.snapshot.state, GameState::Paused);
        let tick = game.snapshot.tick;
        let ticks_until_sweep = game.snapshot.guardian.ticks_until_sweep;
        for _ in 0..30 {
            game.step(InputFrame::default());
        }
        assert_eq!(game.snapshot.tick, tick);
        assert_eq!(game.snapshot.guardian.ticks_until_sweep, ticks_until_sweep);
    }

    #[test]
    fn snapshot_buffers_keep_capacity_across_ticks() {
        let mut game = playing();
        game.step(InputFrame::default());
        let orb_ptr = game.snapshot.orbs.as_ptr();
        let brick_ptr = game.snapshot.bricks.as_ptr();
        let capacities = (
            game.snapshot.orbs.capacity(),
            game.snapshot.bricks.capacity(),
        );
        for _ in 0..120 {
            game.step(InputFrame::default());
        }
        assert_eq!(game.snapshot.orbs.as_ptr(), orb_ptr);
        assert_eq!(game.snapshot.bricks.as_ptr(), brick_ptr);
        assert_eq!(
            (
                game.snapshot.orbs.capacity(),
                game.snapshot.bricks.capacity()
            ),
            capacities
        );
    }

    #[test]
    fn controls_move_launch_pause_resume_and_preserve_edges() {
        let mut game = playing();
        game.step(InputFrame {
            move_x: 1.0,
            precision: true,
            ..InputFrame::default()
        });
        assert!((game.snapshot.paddle.x - 0.1).abs() < 0.0001);
        game.step(InputFrame {
            held_buttons: 1,
            launch_held: true,
            ..InputFrame::default()
        });
        assert!(!game.orb_slots[0].attached);
        game.step(InputFrame {
            held_buttons: 3,
            ..InputFrame::default()
        });
        assert_eq!(game.snapshot.state, GameState::Paused);
        game.step(InputFrame {
            held_buttons: 3,
            ..InputFrame::default()
        });
        assert_eq!(game.snapshot.state, GameState::Paused);
        game.step(InputFrame {
            held_buttons: 1,
            ..InputFrame::default()
        });
        game.step(InputFrame {
            held_buttons: 3,
            ..InputFrame::default()
        });
        assert_eq!(game.snapshot.state, GameState::Playing);
        game.step(InputFrame {
            camera_toggle: true,
            guide_toggle: true,
            ..InputFrame::default()
        });
        assert!(game.snapshot.dynamic_camera);
        assert!(game.snapshot.path_guide);
    }

    #[test]
    fn hit_stop_freezes_simulation_but_keeps_camera_input_responsive() {
        let mut game = playing();
        game.sync_snapshot();
        let tick = game.snapshot.tick;
        let orbs = game.snapshot.orbs.clone();
        game.step(InputFrame {
            hit_stop: true,
            held_buttons: 1,
            camera_toggle: true,
            guide_toggle: true,
            ..InputFrame::default()
        });
        assert_eq!(game.snapshot.tick, tick);
        assert_eq!(game.snapshot.orbs, orbs);
        assert!(game.snapshot.dynamic_camera);
        assert!(game.snapshot.path_guide);
        assert_eq!(game.previous_buttons(), 1);
        assert_eq!(game.launch_buffer, 1);
    }

    #[test]
    fn title_launch_starts_the_run_and_releases_the_attached_orb() {
        let mut game = Gameplay::with_seed(BASE_SEED);
        let events = game.step(InputFrame {
            held_buttons: 1,
            launch_held: true,
            ..InputFrame::default()
        });
        assert_eq!(game.snapshot.state, GameState::Playing);
        assert!(!game.orb_slots[0].attached);
        assert!(
            events
                .iter()
                .any(|entry| entry.kind == GameEventKind::Launch)
        );
    }

    #[test]
    fn pulse_catch_is_single_charge_and_serializes_its_timer() {
        let mut game = playing();
        game.orb_slots[0] = Orb {
            id: 1,
            active: true,
            x: game.snapshot.paddle.x,
            y: -7.6,
            vx: 0.0,
            vy: -0.18,
            ..Orb::default()
        };
        let events = game.step(InputFrame {
            launch: true,
            launch_held: true,
            ..InputFrame::default()
        });
        assert!(!game.pulse_available);
        assert!(game.orb_slots[0].caught);
        assert!(
            events
                .iter()
                .any(|entry| entry.kind == GameEventKind::PulseCatch)
        );
        let encoded = game.encode_state();
        let restored = Gameplay::decode_state(&encoded).unwrap();
        assert_eq!(restored.encode_state(), encoded);
    }

    #[test]
    fn wave_generation_is_seeded_and_has_prism_target() {
        let a = playing();
        let b = playing();
        assert_eq!(a.cells, b.cells);
        assert!(a.cells.iter().any(|cell| cell & 0x80 != 0));
        assert!(a.cells.iter().filter(|cell| **cell != 0).count() >= 6);
    }

    #[test]
    fn prism_core_hit_points_are_fixed_and_base_speed_carries_across_stages() {
        let mut game = playing();
        for wave in 1..=4 {
            game.snapshot.wave.wave = wave;
            game.generate_wave();
            let core = game.cells.iter().find(|cell| **cell & 0x80 != 0).unwrap();
            assert_eq!(core & 0x7f, 3);
        }
        game.snapshot.wave.stage = 0;
        game.snapshot.wave.wave = 5;
        let last_wave_speed = game.ball_speed();
        game.snapshot.wave.stage = 1;
        game.snapshot.wave.wave = 1;
        assert!(game.ball_speed() > last_wave_speed);
    }

    #[test]
    fn target_hit_awards_combo_and_prism_split_is_capped() {
        let mut game = playing();
        game.cells = [0; CELLS];
        game.cells[0] = 1;
        assert_eq!(game.score_target(false, false), 1);
        assert_eq!(game.snapshot.record.score, 35);
        game.cells[0] = 0x81;
        game.orb_slots[0] = Orb {
            id: 1,
            active: true,
            x: 0.0,
            y: 1.0,
            vx: 0.1,
            vy: 0.1,
            ..Orb::default()
        };
        let mut events = Vec::new();
        game.split_orbs(0, &mut events);
        assert_eq!(game.orb_slots.iter().filter(|orb| orb.active).count(), 3);
        game.split_orbs(0, &mut events);
        assert_eq!(game.orb_slots.iter().filter(|orb| orb.active).count(), 3);
    }

    #[test]
    fn clear_wave_and_game_over_are_single_transitions() {
        let mut game = playing();
        game.cells = [0; CELLS];
        let mut events = Vec::new();
        game.clear_wave(&mut events);
        assert_eq!(game.snapshot.state, GameState::StageClear);
        assert_eq!(
            events
                .iter()
                .filter(|e| e.kind == GameEventKind::WaveCleared)
                .count(),
            1
        );
        game.snapshot.record.lives = 1;
        game.lose_life(Orb::default(), &mut events);
        assert_eq!(game.snapshot.state, GameState::GameOver);
        assert_eq!(
            events
                .iter()
                .filter(|e| e.kind == GameEventKind::GameOver)
                .count(),
            1
        );
    }

    #[test]
    fn stage_clear_advances_to_the_next_wave_after_90_ticks() {
        let mut game = playing();
        game.cells = [0; CELLS];
        let mut events = Vec::new();
        game.clear_wave(&mut events);
        assert_eq!(game.clear_timer, 90);
        for _ in 0..90 {
            game.step(InputFrame::default());
        }
        assert_eq!(game.snapshot.state, GameState::Playing);
        assert_eq!(game.snapshot.wave.wave, 2);
        assert!(game.orb_slots[0].attached);
    }

    #[test]
    fn seeded_bot_produces_repeatable_active_play_and_hits() {
        let mut first = Gameplay::with_seed(BASE_SEED);
        let mut second = Gameplay::with_seed(BASE_SEED);
        let mut first_events = Vec::new();
        let mut second_events = Vec::new();
        for _ in 0..1800 {
            first_events.extend(first.step_qa_bot());
            second_events.extend(second.step_qa_bot());
        }
        assert_eq!(first_events, second_events);
        assert_eq!(first.encode_state(), second.encode_state());
        assert!(
            first_events
                .iter()
                .any(|event| event.kind == GameEventKind::Launch)
        );
        assert!(
            first_events
                .iter()
                .any(|event| event.kind == GameEventKind::BrickHit)
        );
        assert!(
            first_events
                .iter()
                .any(|event| event.kind == GameEventKind::PrismHit)
        );
        assert!(
            first_events
                .iter()
                .any(|event| event.kind == GameEventKind::OrbSplit)
        );
        assert!(
            first_events
                .iter()
                .any(|event| event.kind == GameEventKind::Combo)
        );
        assert!(!first.persistence_dirty());
        assert!(first.snapshot.tick >= 1800);
    }

    #[test]
    fn save_load_round_trip_replays_identically() {
        let mut original = Gameplay::with_seed(BASE_SEED);
        for _ in 0..300 {
            original.step_qa_bot();
        }
        let data = original.encode_state();
        assert_eq!(data.len(), 240);
        let mut restored = Gameplay::decode_state(&data).unwrap();
        assert_eq!(restored.encode_state(), data);
        for _ in 0..600 {
            original.step_qa_bot();
            restored.step_qa_bot();
        }
        assert_eq!(original.encode_state(), restored.encode_state());
        let second_state = original.encode_state();
        let mut at_900 = Gameplay::decode_state(&second_state).unwrap();
        for _ in 0..90 {
            original.step_qa_bot();
            at_900.step_qa_bot();
        }
        assert_eq!(original.encode_state(), at_900.encode_state());
    }

    #[test]
    fn rejects_bad_state_without_changing_live_game() {
        let game = playing();
        let before = game.encode_state();
        let mut invalids = Vec::new();
        invalids.push(vec![0; 239]);
        let mut bad = before;
        bad[0] = b'X';
        invalids.push(bad.to_vec());
        let mut bad = before;
        bad[4] = 2;
        invalids.push(rechecksum(bad).to_vec());
        let mut bad = before;
        bad[8] ^= 0x80;
        invalids.push(bad.to_vec());
        let mut bad = before;
        bad[12] = 1;
        invalids.push(rechecksum(bad).to_vec());
        let mut bad = before;
        bad[48..52].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        invalids.push(rechecksum(bad).to_vec());
        let mut bad = before;
        bad[48..52].copy_from_slice(&100.0f32.to_bits().to_le_bytes());
        invalids.push(rechecksum(bad).to_vec());
        let mut bad = before;
        bad[72] = 4;
        invalids.push(rechecksum(bad).to_vec());
        let mut bad = before;
        bad[44..48].fill(0);
        invalids.push(rechecksum(bad).to_vec());
        for bytes in invalids {
            assert!(Gameplay::decode_state(&bytes).is_err());
            assert_eq!(game.encode_state(), before);
        }
    }

    #[test]
    fn persistent_record_is_versioned_crc_checked_and_fixed_size() {
        let record = PersistentRecord {
            best_score: 1234,
            highest_cleared_stage: 7,
            highest_cleared_wave: 5,
        };
        let encoded = encode_persistent(record);
        assert_eq!(encoded.len(), 32);
        assert_eq!(decode_persistent(&encoded), record);
        let mut damaged = encoded;
        damaged[8] ^= 0x80;
        assert_eq!(decode_persistent(&damaged), PersistentRecord::default());
        assert_eq!(decode_persistent(&[]), PersistentRecord::default());
    }

    fn rechecksum(mut data: [u8; 240]) -> [u8; 240] {
        let checksum = crc32(&data[16..240]);
        put_u32(&mut data, 8, checksum);
        data
    }
}
