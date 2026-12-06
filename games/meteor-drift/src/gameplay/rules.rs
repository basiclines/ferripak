use crate::gameplay::bot;
use crate::gameplay::input::{
    FIRE_BUTTON, PAUSE_BUTTON, START_BUTTON, edges, has_player_input, mask,
};
use crate::gameplay::physics::move_entities;
use crate::gameplay::stages;
use crate::gameplay::tuning::{
    ATTRACT_TITLE_TICKS, GAME_OVER_RESET_HOLD_TICKS, STAGE_CLEAR_TICKS, WAVE_CLEAR_SCORE,
};
use crate::gameplay::{BotMode, GameEvent, GameMode, GameSnapshot, GameState, InputFrame};
use crate::gameplay::{arena, combat};

pub fn step(state: &mut GameState, input: InputFrame) -> GameSnapshot {
    state.tick = state.tick.saturating_add(1);
    let mut events = Vec::new();
    let rising = edges(state.skiff.held_buttons, input);
    match state.mode {
        GameMode::Attract => step_attract(state, rising, &mut events),
        GameMode::Paused => step_paused(state, rising, &mut events),
        GameMode::StageClear => step_stage_clear(state, rising, &mut events),
        GameMode::GameOver => step_game_over(state, input, rising, &mut events),
        GameMode::Playing => step_playing(state, input, rising, &mut events),
    }
    state.skiff.held_buttons = mask(input);
    GameSnapshot::from_state(state, events)
}

fn step_attract(state: &mut GameState, rising: u16, events: &mut Vec<GameEvent>) {
    if rising & (START_BUTTON | FIRE_BUTTON) != 0 {
        begin_run(state, BotMode::Off);
        events.push(GameEvent::Menu);
    } else if state.tick >= ATTRACT_TITLE_TICKS {
        begin_run(state, BotMode::Attract);
        events.push(GameEvent::Menu);
    }
}

fn step_paused(state: &mut GameState, rising: u16, events: &mut Vec<GameEvent>) {
    if rising & (PAUSE_BUTTON | START_BUTTON) != 0 {
        state.mode = state.pause_return_mode;
        events.push(GameEvent::Menu);
    }
}

fn step_stage_clear(state: &mut GameState, rising: u16, events: &mut Vec<GameEvent>) {
    if rising & (PAUSE_BUTTON | START_BUTTON) != 0 {
        pause(state);
        return;
    }
    state.arena.wave_tick = state.arena.wave_tick.saturating_add(1);
    if rising & FIRE_BUTTON != 0 || state.arena.wave_tick >= STAGE_CLEAR_TICKS {
        stages::start_next_wave(state);
        state.mode = GameMode::Playing;
        events.push(GameEvent::Menu);
    }
}

fn step_game_over(
    state: &mut GameState,
    input: InputFrame,
    rising: u16,
    events: &mut Vec<GameEvent>,
) {
    if input.select && input.start {
        state.bot.decision_timer = state.bot.decision_timer.saturating_add(1);
        if state.bot.decision_timer >= GAME_OVER_RESET_HOLD_TICKS {
            *state = GameState::default();
            events.push(GameEvent::Menu);
        }
        return;
    } else {
        state.bot.decision_timer = 0;
    }
    if rising & FIRE_BUTTON != 0 || rising & START_BUTTON != 0 {
        begin_run(state, BotMode::Off);
        events.push(GameEvent::Menu);
    }
}

fn step_playing(
    state: &mut GameState,
    input: InputFrame,
    rising: u16,
    events: &mut Vec<GameEvent>,
) {
    if rising & (PAUSE_BUTTON | START_BUTTON) != 0 {
        pause(state);
        events.push(GameEvent::Menu);
        return;
    }
    let effective = if state.bot.mode != BotMode::Off && has_player_input(input) {
        state.bot.mode = BotMode::Off;
        input
    } else if state.bot.mode != BotMode::Off {
        bot::input_for_state(state)
    } else {
        input
    };
    let effective_rising = edges(state.skiff.held_buttons, effective);
    if state.skiff.hit_stop > 0 {
        state.skiff.hit_stop -= 1;
        return;
    }
    update_timers(state);
    combat::update_player(state, effective, effective_rising, events);
    move_entities(state);
    combat::resolve_shot_hits(state, events);
    arena::resolve_ship_collision(state, events);
    if state.mode == GameMode::Playing {
        arena::update_arena(state, events);
        if state.entities.active_meteor_count() == 0 {
            state.mode = GameMode::StageClear;
            state.arena.wave_tick = 0;
            state.skiff.buffered_fire = 0;
            state.skiff.buffered_burst = 0;
            state.score = state.score.saturating_add(WAVE_CLEAR_SCORE);
            events.push(GameEvent::WaveClear);
        }
    }
}

fn begin_run(state: &mut GameState, bot_mode: BotMode) {
    *state = GameState::default();
    state.mode = GameMode::Playing;
    state.bot.mode = bot_mode;
    stages::seed_wave(state);
}

fn pause(state: &mut GameState) {
    state.pause_return_mode = state.mode;
    state.mode = GameMode::Paused;
    state.skiff.buffered_fire = 0;
    state.skiff.buffered_burst = 0;
}

fn update_timers(state: &mut GameState) {
    let combat = &mut state.combat;
    combat.fire_cooldown = combat.fire_cooldown.saturating_sub(1);
    combat.burst_cooldown = combat.burst_cooldown.saturating_sub(1);
    if combat.combo_timer > 0 {
        combat.combo_timer -= 1;
        if combat.combo_timer == 0 {
            combat.combo = 1;
        }
    }
    state.skiff.immunity = state.skiff.immunity.saturating_sub(1);
    state.skiff.respawn = state.skiff.respawn.saturating_sub(1);
    state.skiff.buffered_fire = state.skiff.buffered_fire.saturating_sub(1);
    state.skiff.buffered_burst = state.skiff.buffered_burst.saturating_sub(1);
}
