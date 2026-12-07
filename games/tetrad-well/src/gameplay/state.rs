use super::{
    entities::{
        Board, Coord, GameEvent, GameMode, GameSnapshot, Gravity, INPUT_MOVE_NEG_U,
        INPUT_MOVE_NEG_V, INPUT_MOVE_POS_U, INPUT_MOVE_POS_V, INPUT_ROTATE_SHARD, INPUT_SOFT_DROP,
        INPUT_START, InputFrame, Shard,
    },
    physics::{can_place, landing_shard},
    rules::{INPUT_BUFFER_FRAMES, MAX_LOCK_RESETS},
    stages::{DeterministicRng, shuffled_bag},
};

const TITLE_ATTRACT_DELAY: u64 = 300;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gameplay {
    pub(crate) run: RunState,
    pub(crate) progression: ProgressionState,
    pub(crate) well: WellState,
    pub(crate) queue: PieceQueueState,
    pub(crate) timing: TimingState,
    pub(crate) bot: BotState,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunState {
    pub(crate) frame: u64,
    pub(crate) mode: GameMode,
    pub(crate) prior_mode: GameMode,
    pub(crate) event_flags: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProgressionState {
    pub(crate) score: u64,
    pub(crate) best_score: u64,
    pub(crate) stage: u16,
    pub(crate) combo: u16,
    pub(crate) charge: u8,
    pub(crate) stage_layers: u8,
    pub(crate) total_clears: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WellState {
    pub(crate) gravity: Gravity,
    pub(crate) board: Board,
    pub(crate) active: Option<Shard>,
    pub(crate) held: Option<Shard>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PieceQueueState {
    pub(crate) bag: [Shard; 12],
    pub(crate) bag_cursor: u8,
    pub(crate) rng_state: u32,
    pub(crate) spawn_serial: u32,
    pub(crate) locks: u32,
    pub(crate) hold_used: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TimingState {
    pub(crate) gravity_counter: u16,
    pub(crate) lock_frames: u8,
    pub(crate) lock_resets: u8,
    pub(crate) repeat_u: u8,
    pub(crate) repeat_v: u8,
    pub(crate) rotation_cooldown: u8,
    pub(crate) clear_timer: u8,
    pub(crate) clear_layers: u8,
    pub(crate) buffer_move: i8,
    pub(crate) buffer_rotation: i8,
    pub(crate) buffer_age: u8,
    pub(crate) previous_buttons: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BotState {
    pub(crate) rng_state: u32,
    pub(crate) active: bool,
    pub(crate) target: Option<Shard>,
}

impl Default for Gameplay {
    fn default() -> Self {
        let mut game = Self {
            run: RunState::default(),
            progression: ProgressionState::default(),
            well: WellState::default(),
            queue: PieceQueueState::default(),
            timing: TimingState::default(),
            bot: BotState::default(),
        };
        game.refill_bag();
        game
    }
}

impl Default for TimingState {
    fn default() -> Self {
        Self {
            gravity_counter: 0,
            lock_frames: 0,
            lock_resets: 0,
            repeat_u: 0,
            repeat_v: 0,
            rotation_cooldown: 0,
            clear_timer: 0,
            clear_layers: 0,
            buffer_move: -1,
            buffer_rotation: -1,
            buffer_age: 0,
            previous_buttons: 0,
        }
    }
}

impl Default for BotState {
    fn default() -> Self {
        Self {
            rng_state: 0x5445_5452,
            active: false,
            target: None,
        }
    }
}

impl Gameplay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_run(&mut self, seed: u32) {
        let best_score = self.progression.best_score;
        let bot_active = self.bot.active;
        let seed = seed.max(1);
        *self = Self::default();
        self.progression.best_score = best_score;
        self.run.mode = GameMode::Playing;
        self.well.gravity = Gravity::PositiveX;
        self.queue.rng_state = seed;
        self.bot.rng_state = seed ^ 0x9E37_79B9;
        self.bot.active = bot_active;
        self.refill_bag();
        self.spawn_next();
    }

    pub fn tick(&mut self) -> GameSnapshot {
        if self.bot.active {
            let input = super::bot::input_for(self);
            return self.tick_with_input(input);
        }
        self.tick_with_input(InputFrame::default())
    }

    pub fn tick_with_input(&mut self, input: InputFrame) -> GameSnapshot {
        self.run.event_flags = 0;
        let pressed = input.buttons & !self.timing.previous_buttons;
        if self.run.mode == GameMode::Paused {
            if pressed & INPUT_START != 0 {
                self.run.mode = self.run.prior_mode;
            }
            self.timing.previous_buttons = input.buttons;
            return self.snapshot();
        }
        if self.run.mode == GameMode::Title {
            if input.buttons != 0 {
                self.start_run(self.queue.rng_state.max(1));
                self.timing.previous_buttons = input.buttons;
                return self.snapshot();
            }
            self.run.frame = self.run.frame.saturating_add(1);
            if self.run.frame >= TITLE_ATTRACT_DELAY {
                self.start_run(0x5445_5452);
                self.bot.active = true;
            }
            self.timing.previous_buttons = input.buttons;
            return self.snapshot();
        }
        if self.run.mode == GameMode::GameOver {
            if input.buttons != 0 {
                self.run.mode = GameMode::Title;
                self.run.frame = 0;
                self.well.active = None;
                self.timing.previous_buttons = input.buttons;
            }
            return self.snapshot();
        }
        if pressed & INPUT_START != 0 {
            self.run.prior_mode = self.run.mode;
            self.run.mode = GameMode::Paused;
            self.emit(GameEvent::Paused);
            self.timing.previous_buttons = input.buttons;
            return self.snapshot();
        }

        self.run.frame = self.run.frame.saturating_add(1);
        self.decay_cooldowns();
        if self.run.mode == GameMode::StageClear {
            self.buffer_clear_input(input);
            self.advance_clear();
            self.timing.previous_buttons = input.buttons;
            return self.snapshot();
        }

        let locks_before = self.queue.locks;
        self.apply_inputs(input, pressed);
        if self.run.mode == GameMode::Playing && self.queue.locks == locks_before {
            self.advance_gravity(input.buttons & INPUT_SOFT_DROP != 0);
            self.advance_lock_timer();
        }
        self.progression.best_score = self.progression.best_score.max(self.progression.score);
        self.timing.previous_buttons = input.buttons;
        self.snapshot()
    }

    pub fn snapshot(&self) -> GameSnapshot {
        let ghost = self
            .well
            .active
            .map(|piece| landing_shard(&self.well.board, piece, self.well.gravity));
        GameSnapshot {
            frame: self.run.frame,
            score: self.progression.score,
            best_score: self.progression.best_score,
            stage: self.progression.stage,
            combo: self.progression.combo,
            charge: self.charge(),
            mode: self.run.mode,
            gravity: self.well.gravity,
            occupied: self.well.board.words,
            active: self.well.active,
            ghost,
            next: self.next_piece(),
            held: self.well.held,
            cleared_layers: self.progression.total_clears,
        }
    }

    pub fn save_state(&self) -> Vec<u8> {
        super::save::encode_gameplay(self)
    }

    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), super::save::SaveError> {
        let decoded = super::save::decode_gameplay(bytes)?;
        *self = decoded;
        Ok(())
    }

    pub fn bot_active(&self) -> bool {
        self.bot.active
    }

    pub fn disable_bot(&mut self) {
        self.bot.active = false;
        self.bot.target = None;
    }

    pub fn mode(&self) -> GameMode {
        self.run.mode
    }

    pub fn score(&self) -> u64 {
        self.progression.score
    }

    pub fn set_best_score(&mut self, best_score: u64) {
        self.progression.best_score = self.progression.best_score.max(best_score);
    }

    pub fn lock_count(&self) -> u32 {
        self.queue.locks
    }

    pub fn gravity(&self) -> Gravity {
        self.well.gravity
    }

    pub fn occupied(&self, cell: Coord) -> bool {
        self.well.board.contains(cell)
    }

    pub fn events(&self) -> u16 {
        self.run.event_flags
    }

    pub(crate) fn charge(&self) -> u8 {
        self.progression.charge
    }

    pub(super) fn emit(&mut self, event: GameEvent) {
        self.run.event_flags |= event.flag();
    }

    pub(super) fn spawn_next(&mut self) {
        self.bot.target = None;
        let piece = self.take_piece();
        let spawned = self.spawn_piece(piece);
        if can_place(&self.well.board, spawned, self.well.gravity) {
            self.well.active = Some(spawned);
            self.timing.gravity_counter = 0;
            self.apply_buffered_input();
        } else {
            self.well.active = None;
            self.run.mode = GameMode::GameOver;
            self.emit(GameEvent::GameOver);
        }
    }

    pub(super) fn spawn_piece(&mut self, mut piece: Shard) -> Shard {
        piece.anchor = self.spawn_anchor();
        piece.orientation = 0;
        self.queue.spawn_serial = self.queue.spawn_serial.saturating_add(1);
        piece
    }

    pub(super) fn spawn_anchor(&self) -> Coord {
        match self.well.gravity {
            Gravity::PositiveX => Coord::new(0, 6, 2),
            Gravity::PositiveZ => Coord::new(2, 6, 0),
            Gravity::NegativeX => Coord::new(7, 6, 2),
            Gravity::NegativeZ => Coord::new(2, 6, 7),
        }
    }

    pub(super) fn take_piece(&mut self) -> Shard {
        if self.queue.bag_cursor >= self.queue.bag.len() as u8 {
            self.refill_bag();
        }
        let piece = self.queue.bag[self.queue.bag_cursor as usize];
        self.queue.bag_cursor += 1;
        piece
    }

    fn next_piece(&self) -> Option<Shard> {
        self.queue.bag.get(self.queue.bag_cursor as usize).copied()
    }

    fn refill_bag(&mut self) {
        let (bag, next_seed) = shuffled_bag(self.queue.rng_state.max(1));
        self.queue.bag = bag;
        self.queue.bag_cursor = 0;
        self.queue.rng_state = next_seed;
        let mut bot_rng = DeterministicRng::new(self.bot.rng_state.max(1));
        self.bot.rng_state = bot_rng.next_u32();
    }

    fn apply_buffered_input(&mut self) {
        if self.timing.buffer_age > INPUT_BUFFER_FRAMES {
            self.timing.buffer_move = -1;
            self.timing.buffer_rotation = -1;
            return;
        }
        if self.timing.buffer_move >= 0 {
            let (direction, is_u) = match self.timing.buffer_move {
                0 => (-1, true),
                1 => (1, true),
                2 => (-1, false),
                _ => (1, false),
            };
            self.try_move(direction, is_u);
        }
        if self.timing.buffer_rotation >= 0 {
            self.rotate_active();
        }
        self.timing.buffer_move = -1;
        self.timing.buffer_rotation = -1;
        self.timing.buffer_age = 0;
    }

    fn buffer_clear_input(&mut self, input: InputFrame) {
        let directions = [
            (INPUT_MOVE_NEG_U, 0),
            (INPUT_MOVE_POS_U, 1),
            (INPUT_MOVE_NEG_V, 2),
            (INPUT_MOVE_POS_V, 3),
        ];
        if let Some((_, direction)) = directions
            .into_iter()
            .find(|(mask, _)| input.buttons & mask != 0)
        {
            self.timing.buffer_move = direction;
            self.timing.buffer_age = 0;
        } else if self.timing.buffer_move >= 0 {
            self.timing.buffer_age = self.timing.buffer_age.saturating_add(1);
        }
        if input.buttons & INPUT_ROTATE_SHARD != 0 {
            self.timing.buffer_rotation = 0;
            self.timing.buffer_age = 0;
        }
    }

    pub(super) fn can_step(&self, piece: Shard, delta: Coord) -> bool {
        can_place(
            &self.well.board,
            piece.at_anchor(piece.anchor.shifted(delta)),
            self.well.gravity,
        )
    }

    pub(super) fn reset_lock_if_allowed(&mut self, was_grounded: bool) {
        if was_grounded && self.timing.lock_resets < MAX_LOCK_RESETS {
            self.timing.lock_frames = 0;
            self.timing.lock_resets += 1;
        }
    }

    fn decay_cooldowns(&mut self) {
        self.timing.rotation_cooldown = self.timing.rotation_cooldown.saturating_sub(1);
        if self.timing.buffer_age > 0 {
            self.timing.buffer_age -= 1;
        }
    }
}
