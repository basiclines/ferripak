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
    pub(crate) frame: u64,
    pub(crate) score: u64,
    pub(crate) best_score: u64,
    pub(crate) stage: u16,
    pub(crate) combo: u16,
    pub(crate) charge: u8,
    pub(crate) stage_layers: u8,
    pub(crate) total_clears: u32,
    pub(crate) mode: GameMode,
    pub(crate) prior_mode: GameMode,
    pub(crate) gravity: Gravity,
    pub(crate) board: Board,
    pub(crate) active: Option<Shard>,
    pub(crate) held: Option<Shard>,
    pub(crate) bag: [Shard; 12],
    pub(crate) bag_cursor: u8,
    pub(crate) rng_state: u32,
    pub(crate) bot_rng_state: u32,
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
    pub(crate) hold_used: bool,
    pub(crate) bot_active: bool,
    pub(crate) spawn_serial: u32,
    pub(crate) locks: u32,
    pub(crate) event_flags: u16,
    pub(crate) bot_target: Option<Shard>,
}

impl Default for Gameplay {
    fn default() -> Self {
        let mut game = Self {
            frame: 0,
            score: 0,
            best_score: 0,
            stage: 0,
            combo: 0,
            charge: 0,
            stage_layers: 0,
            total_clears: 0,
            mode: GameMode::Title,
            prior_mode: GameMode::Title,
            gravity: Gravity::PositiveX,
            board: Board::default(),
            active: None,
            held: None,
            bag: [Shard::default(); 12],
            bag_cursor: 0,
            rng_state: 1,
            bot_rng_state: 0x5445_5452,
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
            hold_used: false,
            bot_active: false,
            spawn_serial: 0,
            locks: 0,
            event_flags: 0,
            bot_target: None,
        };
        game.refill_bag();
        game
    }
}

impl Gameplay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_run(&mut self, seed: u32) {
        let best_score = self.best_score;
        let seed = seed.max(1);
        *self = Self {
            best_score,
            mode: GameMode::Playing,
            prior_mode: GameMode::Title,
            gravity: Gravity::PositiveX,
            rng_state: seed,
            bot_rng_state: seed ^ 0x9E37_79B9,
            ..Self::default()
        };
        self.refill_bag();
        self.spawn_next();
    }

    pub fn tick(&mut self) -> GameSnapshot {
        if self.bot_active {
            let input = super::bot::input_for(self);
            return self.tick_with_input(input);
        }
        self.tick_with_input(InputFrame::default())
    }

    pub fn tick_with_input(&mut self, input: InputFrame) -> GameSnapshot {
        self.event_flags = 0;
        let pressed = input.buttons & !self.previous_buttons;
        if self.mode == GameMode::Paused {
            if pressed & INPUT_START != 0 {
                self.mode = self.prior_mode;
            }
            self.previous_buttons = input.buttons;
            return self.snapshot();
        }
        if self.mode == GameMode::Title {
            if input.buttons != 0 {
                self.start_run(self.rng_state.max(1));
                self.previous_buttons = input.buttons;
                return self.snapshot();
            }
            self.frame = self.frame.saturating_add(1);
            if self.frame >= TITLE_ATTRACT_DELAY {
                self.start_run(0x5445_5452);
                self.bot_active = true;
            }
            self.previous_buttons = input.buttons;
            return self.snapshot();
        }
        if self.mode == GameMode::GameOver {
            if input.buttons != 0 {
                self.mode = GameMode::Title;
                self.frame = 0;
                self.active = None;
                self.previous_buttons = input.buttons;
            }
            return self.snapshot();
        }
        if pressed & INPUT_START != 0 {
            self.prior_mode = self.mode;
            self.mode = GameMode::Paused;
            self.emit(GameEvent::Paused);
            self.previous_buttons = input.buttons;
            return self.snapshot();
        }

        self.frame = self.frame.saturating_add(1);
        self.decay_cooldowns();
        if self.mode == GameMode::StageClear {
            self.buffer_clear_input(input);
            self.advance_clear();
            self.previous_buttons = input.buttons;
            return self.snapshot();
        }

        let locks_before = self.locks;
        self.apply_inputs(input, pressed);
        if self.mode == GameMode::Playing && self.locks == locks_before {
            self.advance_gravity(input.buttons & INPUT_SOFT_DROP != 0);
            self.advance_lock_timer();
        }
        self.best_score = self.best_score.max(self.score);
        self.previous_buttons = input.buttons;
        self.snapshot()
    }

    pub fn snapshot(&self) -> GameSnapshot {
        let ghost = self
            .active
            .map(|piece| landing_shard(&self.board, piece, self.gravity));
        GameSnapshot {
            frame: self.frame,
            score: self.score,
            best_score: self.best_score,
            stage: self.stage,
            combo: self.combo,
            charge: self.charge(),
            mode: self.mode,
            gravity: self.gravity,
            occupied: self.board.words,
            active: self.active,
            ghost,
            next: self.next_piece(),
            held: self.held,
            cleared_layers: self.total_clears,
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
        self.bot_active
    }

    pub fn disable_bot(&mut self) {
        self.bot_active = false;
        self.bot_target = None;
    }

    pub fn mode(&self) -> GameMode {
        self.mode
    }

    pub fn score(&self) -> u64 {
        self.score
    }

    pub fn set_best_score(&mut self, best_score: u64) {
        self.best_score = self.best_score.max(best_score);
    }

    pub fn lock_count(&self) -> u32 {
        self.locks
    }

    pub fn gravity(&self) -> Gravity {
        self.gravity
    }

    pub fn occupied(&self, cell: Coord) -> bool {
        self.board.contains(cell)
    }

    pub fn events(&self) -> u16 {
        self.event_flags
    }

    pub(crate) fn charge(&self) -> u8 {
        self.charge
    }

    pub(super) fn emit(&mut self, event: GameEvent) {
        self.event_flags |= event.flag();
    }

    pub(super) fn spawn_next(&mut self) {
        self.bot_target = None;
        let piece = self.take_piece();
        let spawned = self.spawn_piece(piece);
        if can_place(&self.board, spawned, self.gravity) {
            self.active = Some(spawned);
            self.gravity_counter = 0;
            self.apply_buffered_input();
        } else {
            self.active = None;
            self.mode = GameMode::GameOver;
            self.emit(GameEvent::GameOver);
        }
    }

    pub(super) fn spawn_piece(&mut self, mut piece: Shard) -> Shard {
        piece.anchor = self.spawn_anchor();
        piece.orientation = 0;
        self.spawn_serial = self.spawn_serial.saturating_add(1);
        piece
    }

    pub(super) fn spawn_anchor(&self) -> Coord {
        match self.gravity {
            Gravity::PositiveX => Coord::new(0, 6, 2),
            Gravity::PositiveZ => Coord::new(2, 6, 0),
            Gravity::NegativeX => Coord::new(7, 6, 2),
            Gravity::NegativeZ => Coord::new(2, 6, 7),
        }
    }

    pub(super) fn take_piece(&mut self) -> Shard {
        if self.bag_cursor >= self.bag.len() as u8 {
            self.refill_bag();
        }
        let piece = self.bag[self.bag_cursor as usize];
        self.bag_cursor += 1;
        piece
    }

    fn next_piece(&self) -> Option<Shard> {
        self.bag.get(self.bag_cursor as usize).copied()
    }

    fn refill_bag(&mut self) {
        let (bag, next_seed) = shuffled_bag(self.rng_state.max(1));
        self.bag = bag;
        self.bag_cursor = 0;
        self.rng_state = next_seed;
        let mut bot_rng = DeterministicRng::new(self.bot_rng_state.max(1));
        self.bot_rng_state = bot_rng.next_u32();
    }

    fn apply_buffered_input(&mut self) {
        if self.buffer_age > INPUT_BUFFER_FRAMES {
            self.buffer_move = -1;
            self.buffer_rotation = -1;
            return;
        }
        if self.buffer_move >= 0 {
            let (direction, is_u) = match self.buffer_move {
                0 => (-1, true),
                1 => (1, true),
                2 => (-1, false),
                _ => (1, false),
            };
            self.try_move(direction, is_u);
        }
        if self.buffer_rotation >= 0 {
            self.rotate_active();
        }
        self.buffer_move = -1;
        self.buffer_rotation = -1;
        self.buffer_age = 0;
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
            self.buffer_move = direction;
            self.buffer_age = 0;
        } else if self.buffer_move >= 0 {
            self.buffer_age = self.buffer_age.saturating_add(1);
        }
        if input.buttons & INPUT_ROTATE_SHARD != 0 {
            self.buffer_rotation = 0;
            self.buffer_age = 0;
        }
    }

    pub(super) fn can_step(&self, piece: Shard, delta: Coord) -> bool {
        can_place(
            &self.board,
            piece.at_anchor(piece.anchor.shifted(delta)),
            self.gravity,
        )
    }

    pub(super) fn reset_lock_if_allowed(&mut self, was_grounded: bool) {
        if was_grounded && self.lock_resets < MAX_LOCK_RESETS {
            self.lock_frames = 0;
            self.lock_resets += 1;
        }
    }

    fn decay_cooldowns(&mut self) {
        self.rotation_cooldown = self.rotation_cooldown.saturating_sub(1);
        if self.buffer_age > 0 {
            self.buffer_age -= 1;
        }
    }
}
