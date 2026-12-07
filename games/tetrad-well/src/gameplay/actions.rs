use super::{
    entities::{
        Coord, GameEvent, GameMode, INPUT_HARD_DROP, INPUT_HOLD, INPUT_MOVE_NEG_U,
        INPUT_MOVE_NEG_V, INPUT_MOVE_POS_U, INPUT_MOVE_POS_V, INPUT_ROTATE_GRAVITY,
        INPUT_ROTATE_SHARD, INPUT_SHOCKWAVE, InputFrame,
    },
    physics::{can_place, landing_shard, resolve_cascades},
    rules::{
        GRAVITY_ROTATION_COOLDOWN, HORIZONTAL_REPEAT_DELAY, HORIZONTAL_REPEAT_RATE,
        SHOCKWAVE_CHARGE, shard_cells,
    },
    state::Gameplay,
};

impl Gameplay {
    pub(super) fn apply_inputs(&mut self, input: InputFrame, pressed: u16) {
        let negative_u = input.buttons & INPUT_MOVE_NEG_U != 0;
        let positive_u = input.buttons & INPUT_MOVE_POS_U != 0;
        let negative_v = input.buttons & INPUT_MOVE_NEG_V != 0;
        let positive_v = input.buttons & INPUT_MOVE_POS_V != 0;
        let move_u = match (negative_u, positive_u) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        let move_v = match (negative_v, positive_v) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        self.repeat_axis(move_u, true, pressed);
        self.repeat_axis(move_v, false, pressed);

        if pressed & INPUT_ROTATE_SHARD != 0 {
            self.rotate_active();
        }
        if pressed & INPUT_HOLD != 0 {
            self.hold_active();
        }
        if pressed & INPUT_ROTATE_GRAVITY != 0 {
            self.rotate_gravity();
        }
        if pressed & INPUT_SHOCKWAVE != 0 {
            self.shockwave();
        }
        if pressed & INPUT_HARD_DROP != 0 {
            self.hard_drop();
        }
    }

    fn repeat_axis(&mut self, direction: i8, is_u: bool, pressed: u16) {
        if direction == 0 {
            if is_u {
                self.timing.repeat_u = 0;
            } else {
                self.timing.repeat_v = 0;
            }
            return;
        }
        let mask = if is_u {
            if direction < 0 {
                INPUT_MOVE_NEG_U
            } else {
                INPUT_MOVE_POS_U
            }
        } else if direction < 0 {
            INPUT_MOVE_NEG_V
        } else {
            INPUT_MOVE_POS_V
        };
        let repeat = if is_u {
            self.timing.repeat_u
        } else {
            self.timing.repeat_v
        };
        let due = pressed & mask != 0
            || repeat == 0
            || repeat >= HORIZONTAL_REPEAT_DELAY
                && (repeat - HORIZONTAL_REPEAT_DELAY) % HORIZONTAL_REPEAT_RATE == 0;
        if is_u {
            self.timing.repeat_u = repeat.saturating_add(1);
        } else {
            self.timing.repeat_v = repeat.saturating_add(1);
        }
        if due {
            self.try_move(direction, is_u);
        }
    }

    pub(super) fn try_move(&mut self, direction: i8, is_u: bool) {
        let Some(mut piece) = self.well.active else {
            return;
        };
        let grounded = !self.can_step(piece, self.well.gravity.delta());
        let delta = if is_u {
            Coord::new(0, direction, 0)
        } else if self.well.gravity.axis() == 0 {
            Coord::new(0, 0, direction)
        } else {
            Coord::new(direction, 0, 0)
        };
        piece.anchor = piece.anchor.shifted(delta);
        if can_place(&self.well.board, piece, self.well.gravity) {
            self.well.active = Some(piece);
            self.emit(GameEvent::Moved);
            self.reset_lock_if_allowed(grounded);
        }
    }

    pub(super) fn rotate_active(&mut self) {
        let Some(mut piece) = self.well.active else {
            return;
        };
        let grounded = !self.can_step(piece, self.well.gravity.delta());
        piece.orientation = piece.orientation.wrapping_add(1) & 3;
        let lateral = if self.well.gravity.axis() == 0 {
            Coord::new(0, 0, 1)
        } else {
            Coord::new(1, 0, 0)
        };
        let candidates = [
            Coord::default(),
            Coord::new(0, 1, 0),
            Coord::new(0, -1, 0),
            lateral,
            Coord::new(-lateral.x, 0, -lateral.z),
            Coord::new(0, 1, lateral.z),
            Coord::new(0, -1, -lateral.z),
        ];
        if let Some(offset) = candidates.into_iter().find(|offset| {
            can_place(
                &self.well.board,
                piece.at_anchor(piece.anchor.shifted(*offset)),
                self.well.gravity,
            )
        }) {
            piece.anchor = piece.anchor.shifted(offset);
            self.well.active = Some(piece);
            self.emit(GameEvent::ShardRotated);
            self.reset_lock_if_allowed(grounded);
        }
    }

    fn hold_active(&mut self) {
        if self.queue.hold_used {
            return;
        }
        let Some(mut current) = self.well.active.take() else {
            return;
        };
        current.orientation = 0;
        current.anchor = self.spawn_anchor();
        let replacement = self.well.held.take().unwrap_or_else(|| self.take_piece());
        self.well.held = Some(current);
        let spawned = self.spawn_piece(replacement);
        if can_place(&self.well.board, spawned, self.well.gravity) {
            self.well.active = Some(spawned);
        } else {
            self.well.active = None;
            self.run.mode = GameMode::GameOver;
            self.emit(GameEvent::GameOver);
        }
        self.queue.hold_used = true;
        self.timing.lock_frames = 0;
        self.timing.lock_resets = 0;
        self.bot.target = None;
        self.emit(GameEvent::Held);
    }

    fn rotate_gravity(&mut self) {
        if self.timing.rotation_cooldown != 0 || self.run.mode != GameMode::Playing {
            return;
        }
        let Some(mut active) = self.well.active else {
            return;
        };
        self.well.gravity = self.well.gravity.next();
        self.bot.target = None;
        self.emit(GameEvent::GravityChanged);
        self.timing.rotation_cooldown = GRAVITY_ROTATION_COOLDOWN;
        super::physics::move_board_with_gravity(&mut self.well.board, self.well.gravity);
        active.anchor = self.spawn_anchor();
        active.orientation = 0;
        if can_place(&self.well.board, active, self.well.gravity) {
            self.well.active = Some(active);
        } else {
            self.run.mode = GameMode::GameOver;
            self.well.active = None;
            self.emit(GameEvent::GameOver);
            return;
        }
        let cleared =
            super::physics::complete_layers(&self.well.board, self.well.gravity).len() as u8;
        if cleared > 0 {
            self.emit(GameEvent::LayerCleared);
            self.timing.clear_layers = cleared;
            self.timing.clear_timer = super::rules::CLEAR_ANIMATION_FRAMES;
            self.run.mode = GameMode::StageClear;
        }
    }

    fn shockwave(&mut self) {
        if self.charge() < SHOCKWAVE_CHARGE {
            return;
        }
        let Some(landing) = self
            .well
            .active
            .map(|piece| landing_shard(&self.well.board, piece, self.well.gravity))
        else {
            return;
        };
        let cells = shard_cells(landing, self.well.gravity);
        let (sum_u, sum_v) = cells.iter().fold((0i16, 0i16), |(u, v), cell| {
            if self.well.gravity.axis() == 0 {
                (u + i16::from(cell.y), v + i16::from(cell.z))
            } else {
                (u + i16::from(cell.y), v + i16::from(cell.x))
            }
        });
        let center_u = (sum_u / 4) as i8;
        let center_v = (sum_v / 4) as i8;
        let axis = if self.well.gravity.axis() == 0 {
            cells[0].x
        } else {
            cells[0].z
        };
        for du in -1..=1 {
            for dv in -1..=1 {
                let cell = if self.well.gravity.axis() == 0 {
                    Coord::new(axis, center_u + du, center_v + dv)
                } else {
                    Coord::new(center_v + dv, center_u + du, axis)
                };
                self.well.board.set(cell, false);
            }
        }
        resolve_cascades(&mut self.well.board, self.well.gravity);
        self.progression.charge = 0;
        self.bot.target = None;
        self.emit(GameEvent::Shockwave);
    }

    fn hard_drop(&mut self) {
        let Some(piece) = self.well.active else {
            return;
        };
        let landing = landing_shard(&self.well.board, piece, self.well.gravity);
        let distance = (piece.anchor.x - landing.anchor.x).unsigned_abs() as u64
            + (piece.anchor.z - landing.anchor.z).unsigned_abs() as u64;
        self.progression.score = self.progression.score.saturating_add(distance * 2);
        self.emit(GameEvent::HardDrop);
        self.lock_piece(landing);
    }
}
