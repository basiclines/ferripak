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
        let Some(piece) = self.active else {
            return;
        };
        let interval = if soft_drop {
            SOFT_DROP_FRAMES
        } else {
            gravity_interval(self.stage)
        };
        self.gravity_counter = self.gravity_counter.saturating_add(1);
        if self.gravity_counter < interval {
            return;
        }
        self.gravity_counter = 0;
        if self.can_step(piece, self.gravity.delta()) {
            let mut moved = piece;
            moved.anchor = moved.anchor.shifted(self.gravity.delta());
            self.active = Some(moved);
            if soft_drop {
                self.score = self.score.saturating_add(1);
                self.emit(GameEvent::Moved);
            }
            self.lock_frames = 0;
        }
    }

    pub(super) fn advance_lock_timer(&mut self) {
        let Some(piece) = self.active else {
            return;
        };
        if self.can_step(piece, self.gravity.delta()) {
            self.lock_frames = 0;
            return;
        }
        self.lock_frames = self.lock_frames.saturating_add(1);
        if self.lock_frames >= GROUND_LOCK_GRACE {
            self.lock_piece(piece);
        }
    }

    pub(super) fn advance_clear(&mut self) {
        if self.clear_timer == CLEAR_ANIMATION_FRAMES / 2 {
            let count = clear_complete_layers(&mut self.board, self.gravity);
            let (cascade_count, _) = resolve_cascades(&mut self.board, self.gravity);
            let cleared = count.saturating_add(cascade_count).max(self.clear_layers);
            if cascade_count > 0 {
                self.emit(GameEvent::Cascade);
            }
            self.score = self.score.saturating_add(layer_score(cleared, self.stage));
            self.combo = self.combo.saturating_add(1).min(255);
            self.score = self.score.saturating_add(combo_score(self.stage));
            self.charge = self
                .charge
                .saturating_add(if cleared > 1 { 2 } else { 1 })
                .min(MAX_CHARGE);
            self.total_clears = self.total_clears.saturating_add(cleared as u32);
            let mut progressed = self.stage_layers.saturating_add(cleared);
            while progressed >= 10 {
                self.stage = self.stage.saturating_add(1);
                progressed -= 10;
                self.emit(GameEvent::StageAdvanced);
            }
            self.stage_layers = progressed;
            self.best_score = self.best_score.max(self.score);
        }
        self.clear_timer = self.clear_timer.saturating_sub(1);
        if self.clear_timer == 0 {
            self.mode = GameMode::Playing;
            self.clear_layers = 0;
            if let Some(active) = self.active {
                if !can_place(&self.board, active, self.gravity) {
                    self.active = None;
                    self.mode = GameMode::GameOver;
                    self.emit(GameEvent::GameOver);
                }
            } else {
                self.spawn_next();
            }
        }
    }

    pub(super) fn lock_piece(&mut self, piece: Shard) {
        self.bot_target = None;
        if !place_shard(&mut self.board, piece, self.gravity) {
            self.mode = GameMode::GameOver;
            self.active = None;
            self.emit(GameEvent::GameOver);
            return;
        }
        self.emit(GameEvent::Locked);
        self.active = None;
        self.locks = self.locks.saturating_add(1);
        self.hold_used = false;
        self.lock_frames = 0;
        self.lock_resets = 0;
        let count = complete_layers(&self.board, self.gravity).len() as u8;
        if count > 0 {
            self.emit(GameEvent::LayerCleared);
            self.clear_layers = count;
            self.clear_timer = CLEAR_ANIMATION_FRAMES;
            self.mode = GameMode::StageClear;
        } else {
            self.combo = 0;
            self.spawn_next();
        }
    }
}
