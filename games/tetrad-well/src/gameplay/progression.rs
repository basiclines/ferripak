use super::{
    entities::{GameEvent, GameMode, Shard},
    physics::{can_place, clear_complete_layers, complete_layers, place_shard, resolve_cascades},
    rules::{
        CLEAR_ANIMATION_FRAMES, GROUND_LOCK_GRACE, MAX_CHARGE, SOFT_DROP_FRAMES, combo_score,
        gravity_interval, layer_score,
    },
    state::Gameplay,
};

impl Gameplay {
    pub(super) fn advance_gravity(&mut self, soft_drop: bool) {
        let Some(piece) = self.well.active else {
            return;
        };
        let interval = if soft_drop {
            SOFT_DROP_FRAMES
        } else {
            gravity_interval(self.progression.stage)
        };
        self.timing.gravity_counter = self.timing.gravity_counter.saturating_add(1);
        if self.timing.gravity_counter < interval {
            return;
        }
        self.timing.gravity_counter = 0;
        if self.can_step(piece, self.well.gravity.delta()) {
            let mut moved = piece;
            moved.anchor = moved.anchor.shifted(self.well.gravity.delta());
            self.well.active = Some(moved);
            if soft_drop {
                self.progression.score = self.progression.score.saturating_add(1);
                self.emit(GameEvent::Moved);
            }
            self.timing.lock_frames = 0;
        }
    }

    pub(super) fn advance_lock_timer(&mut self) {
        let Some(piece) = self.well.active else {
            return;
        };
        if self.can_step(piece, self.well.gravity.delta()) {
            self.timing.lock_frames = 0;
            return;
        }
        self.timing.lock_frames = self.timing.lock_frames.saturating_add(1);
        if self.timing.lock_frames >= GROUND_LOCK_GRACE {
            self.lock_piece(piece);
        }
    }

    pub(super) fn advance_clear(&mut self) {
        if self.timing.clear_timer == CLEAR_ANIMATION_FRAMES / 2 {
            let count = clear_complete_layers(&mut self.well.board, self.well.gravity);
            let (cascade_count, _) = resolve_cascades(&mut self.well.board, self.well.gravity);
            let cleared = count
                .saturating_add(cascade_count)
                .max(self.timing.clear_layers);
            if cascade_count > 0 {
                self.emit(GameEvent::Cascade);
            }
            self.progression.score = self
                .progression
                .score
                .saturating_add(layer_score(cleared, self.progression.stage));
            self.progression.combo = self.progression.combo.saturating_add(1).min(255);
            self.progression.score = self
                .progression
                .score
                .saturating_add(combo_score(self.progression.stage));
            self.progression.charge = self
                .progression
                .charge
                .saturating_add(if cleared > 1 { 2 } else { 1 })
                .min(MAX_CHARGE);
            self.progression.total_clears =
                self.progression.total_clears.saturating_add(cleared as u32);
            let mut progressed = self.progression.stage_layers.saturating_add(cleared);
            while progressed >= 10 {
                self.progression.stage = self.progression.stage.saturating_add(1);
                progressed -= 10;
                self.emit(GameEvent::StageAdvanced);
            }
            self.progression.stage_layers = progressed;
            self.progression.best_score = self.progression.best_score.max(self.progression.score);
        }
        self.timing.clear_timer = self.timing.clear_timer.saturating_sub(1);
        if self.timing.clear_timer == 0 {
            self.run.mode = GameMode::Playing;
            self.timing.clear_layers = 0;
            if let Some(active) = self.well.active {
                if !can_place(&self.well.board, active, self.well.gravity) {
                    self.well.active = None;
                    self.run.mode = GameMode::GameOver;
                    self.emit(GameEvent::GameOver);
                }
            } else {
                self.spawn_next();
            }
        }
    }

    pub(super) fn lock_piece(&mut self, piece: Shard) {
        self.bot.target = None;
        if !place_shard(&mut self.well.board, piece, self.well.gravity) {
            self.run.mode = GameMode::GameOver;
            self.well.active = None;
            self.emit(GameEvent::GameOver);
            return;
        }
        self.emit(GameEvent::Locked);
        self.well.active = None;
        self.queue.locks = self.queue.locks.saturating_add(1);
        self.queue.hold_used = false;
        self.timing.lock_frames = 0;
        self.timing.lock_resets = 0;
        let count = complete_layers(&self.well.board, self.well.gravity).len() as u8;
        if count > 0 {
            self.emit(GameEvent::LayerCleared);
            self.timing.clear_layers = count;
            self.timing.clear_timer = CLEAR_ANIMATION_FRAMES;
            self.run.mode = GameMode::StageClear;
        } else {
            self.progression.combo = 0;
            self.spawn_next();
        }
    }
}
