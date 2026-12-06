use crate::gameplay::bot;
use crate::gameplay::entities::{GravityCore, Meteor, MeteorSize, Shot};
use crate::gameplay::input::{
    BURST_BUTTON, FIRE_BUTTON, PAUSE_BUTTON, START_BUTTON, edges, has_player_input, mask,
};
use crate::gameplay::physics::{
    CORE_LIFETIME, Q16_ONE, SHOT_SPEED, apply_controls, cosine, distance_squared, move_entities,
    mul_q16, sine,
};
use crate::gameplay::stages;
use crate::gameplay::{BotMode, GameEvent, GameMode, GameSnapshot, GameState, InputFrame};

const FIRE_INTERVAL: u16 = 9;
const FIRE_BUFFER_TICKS: u16 = 6;
const BURST_BUFFER_TICKS: u16 = 6;
const COMBO_WINDOW: u16 = 120;
const STAGE_CLEAR_TICKS: u32 = 90;
const RESPAWN_IMMUNITY: u16 = 90;
const SHIP_COLLISION_RADIUS: i32 = Q16_ONE * 3 / 5;
const GRAVITY_BURST_COST: u16 = 100;
const GRAVITY_BURST_LIFETIME: u16 = 36;
const FRAGMENT_HEADING_MIN: u32 = 8_192;
const FRAGMENT_HEADING_MAX: u32 = 57_344;
const MEDIUM_FRAGMENT_SPEED: i32 = 1_500;
const SMALL_FRAGMENT_SPEED: i32 = 2_097;
const TINY_FRAGMENT_SPEED: i32 = 2_752;

pub fn step(state: &mut GameState, input: InputFrame) -> GameSnapshot {
    state.tick = state.tick.saturating_add(1);
    let mut events = Vec::new();
    let rising = edges(state.skiff.held_buttons, input);
    match state.mode {
        GameMode::Attract => step_attract(state, input, &mut events),
        GameMode::Paused => step_paused(state, rising, &mut events),
        GameMode::StageClear => step_stage_clear(state, input, rising, &mut events),
        GameMode::GameOver => step_game_over(state, input, rising, &mut events),
        GameMode::Playing => step_playing(state, input, rising, &mut events),
    }
    state.skiff.held_buttons = mask(input);
    GameSnapshot::from_state(state, events)
}

fn step_attract(state: &mut GameState, input: InputFrame, events: &mut Vec<GameEvent>) {
    if input.start || input.fire {
        begin_run(state, BotMode::Off);
        events.push(GameEvent::Menu);
    } else if state.tick >= 120 {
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

fn step_stage_clear(
    state: &mut GameState,
    input: InputFrame,
    rising: u16,
    events: &mut Vec<GameEvent>,
) {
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
    if input.select && input.start {
        state.bot.decision_timer = state.bot.decision_timer.saturating_add(1);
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
        if state.bot.decision_timer >= 60 {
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
    if state.skiff.hit_stop > 0 {
        state.skiff.hit_stop -= 1;
        return;
    }
    update_timers(state);
    update_player(state, effective, rising, events);
    move_entities(state);
    resolve_shot_hits(state, events);
    resolve_ship_collision(state, events);
    if state.mode == GameMode::Playing {
        update_arena(state, events);
        if state.entities.active_meteor_count() == 0 {
            state.mode = GameMode::StageClear;
            state.arena.wave_tick = 0;
            state.skiff.buffered_fire = 0;
            state.skiff.buffered_burst = 0;
            state.score = state.score.saturating_add(100);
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

fn update_player(
    state: &mut GameState,
    input: InputFrame,
    rising: u16,
    events: &mut Vec<GameEvent>,
) {
    apply_controls(&mut state.skiff, input);
    if input.thrust {
        events.push(GameEvent::Thrust);
    }
    if input.fire {
        state.skiff.buffered_fire = FIRE_BUFFER_TICKS;
    }
    if (input.fire || state.skiff.buffered_fire > 0)
        && state.combat.fire_cooldown == 0
        && state.entities.active_shot_count() < 4
    {
        spawn_shot(state);
        state.combat.fire_cooldown = FIRE_INTERVAL;
        state.skiff.buffered_fire = 0;
        events.push(GameEvent::PulseFired);
    }
    if rising & BURST_BUTTON != 0 && state.combat.burst_charge == GRAVITY_BURST_COST {
        state.skiff.buffered_burst = BURST_BUFFER_TICKS;
    }
    if state.skiff.buffered_burst > 0 {
        if state.combat.burst_charge != GRAVITY_BURST_COST {
            state.skiff.buffered_burst = 0;
        } else if state.combat.burst_cooldown == 0 && spawn_burst(state) {
            state.combat.burst_charge = 0;
            state.combat.burst_cooldown = GRAVITY_BURST_LIFETIME;
            state.skiff.buffered_burst = 0;
            events.push(GameEvent::GravityBurst);
        }
    }
}

fn spawn_shot(state: &mut GameState) {
    let Some(slot) = state.entities.shots.iter().position(|shot| !shot.active) else {
        return;
    };
    let id = state.allocate_id();
    let direction_x = cosine(state.skiff.heading);
    let direction_y = sine(state.skiff.heading);
    state.entities.shots[slot] = Shot {
        active: true,
        bent: false,
        id,
        x: state.skiff.x,
        y: state.skiff.y,
        vx: state
            .skiff
            .vx
            .saturating_add(mul_q16(SHOT_SPEED, direction_x)),
        vy: state
            .skiff
            .vy
            .saturating_add(mul_q16(SHOT_SPEED, direction_y)),
        age: 0,
    };
}

fn spawn_burst(state: &mut GameState) -> bool {
    let Some(slot) = state.entities.cores.iter().position(|core| !core.active) else {
        return false;
    };
    let id = state.allocate_id();
    state.entities.cores[slot] = GravityCore {
        active: true,
        burst: true,
        id,
        x: state.skiff.x,
        y: state.skiff.y,
        age: 0,
        lifetime: GRAVITY_BURST_LIFETIME,
        radius: 6 * Q16_ONE,
    };
    true
}

fn resolve_shot_hits(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let mut meteor_ids: Vec<u32> = state
        .entities
        .meteors
        .iter()
        .filter(|meteor| meteor.active)
        .map(|meteor| meteor.id)
        .collect();
    let mut shot_ids: Vec<u32> = state
        .entities
        .shots
        .iter()
        .filter(|shot| shot.active)
        .map(|shot| shot.id)
        .collect();
    meteor_ids.sort_unstable();
    shot_ids.sort_unstable();
    for shot_id in shot_ids {
        let Some(shot_index) = state
            .entities
            .shots
            .iter()
            .position(|shot| shot.active && shot.id == shot_id)
        else {
            continue;
        };
        for &meteor_id in &meteor_ids {
            let Some(meteor_index) = state
                .entities
                .meteors
                .iter()
                .position(|meteor| meteor.active && meteor.id == meteor_id)
            else {
                continue;
            };
            if shot_overlaps_meteor(state, shot_index, meteor_index) {
                let shot = state.entities.shots[shot_index];
                let meteor = state.entities.meteors[meteor_index];
                state.entities.shots[shot_index].active = false;
                state.entities.meteors[meteor_index].active = false;
                score_hit(state, meteor.size, shot.bent);
                split_meteor(state, meteor, events);
                state.skiff.hit_stop = state.skiff.hit_stop.max(meteor.size.hit_stop());
                events.push(GameEvent::MeteorHit);
                break;
            }
        }
    }
}

fn shot_overlaps_meteor(state: &GameState, shot: usize, meteor: usize) -> bool {
    let shot = state.entities.shots[shot];
    let meteor = state.entities.meteors[meteor];
    let radius = meteor.size.radius() + Q16_ONE / 5;
    distance_squared(shot.x, shot.y, meteor.x, meteor.y) <= i128::from(radius).pow(2)
}

fn score_hit(state: &mut GameState, size: MeteorSize, bent: bool) {
    if state.combat.combo_timer == 0 {
        state.combat.combo = 1;
    } else {
        state.combat.combo = (state.combat.combo + 1).min(4);
    }
    state.combat.combo_timer = COMBO_WINDOW;
    let base = size.score() + if bent { 25 } else { 0 };
    state.score = state
        .score
        .saturating_add(base.saturating_mul(u32::from(state.combat.combo)));
    if bent {
        state.combat.burst_charge = (state.combat.burst_charge + 20).min(100);
    }
}

fn split_meteor(state: &mut GameState, meteor: Meteor, events: &mut Vec<GameEvent>) {
    if meteor.size == MeteorSize::Large {
        let core_child = meteor.has_core || meteor.anchor;
        spawn_fragment(state, meteor, MeteorSize::Medium, core_child);
        spawn_fragment(state, meteor, MeteorSize::Medium, false);
    } else if meteor.size == MeteorSize::Medium {
        if meteor.has_core {
            spawn_core(state, meteor.x, meteor.y);
            events.push(GameEvent::CoreReveal);
        }
        spawn_fragment(state, meteor, MeteorSize::Small, false);
        spawn_fragment(state, meteor, MeteorSize::Small, false);
    }
}

fn spawn_fragment(state: &mut GameState, parent: Meteor, size: MeteorSize, has_core: bool) {
    let Some(slot) = state
        .entities
        .meteors
        .iter()
        .position(|meteor| !meteor.active)
    else {
        return;
    };
    let angle = (parent.heading as u32
        + state.random_range(FRAGMENT_HEADING_MIN, FRAGMENT_HEADING_MAX)) as u16;
    let speed = match size {
        MeteorSize::Large => MEDIUM_FRAGMENT_SPEED,
        MeteorSize::Medium => SMALL_FRAGMENT_SPEED,
        MeteorSize::Small => TINY_FRAGMENT_SPEED,
    };
    let id = state.allocate_id();
    state.entities.meteors[slot] = Meteor {
        active: true,
        size,
        has_core,
        anchor: false,
        id,
        x: parent.x,
        y: parent.y,
        vx: parent.vx / 2 + mul_q16(speed, cosine(angle)),
        vy: parent.vy / 2 + mul_q16(speed, sine(angle)),
        heading: angle,
        spin: (state.random_range(8, 24) as i16) - 16,
        integrity: 1,
        age: 0,
    };
}

fn spawn_core(state: &mut GameState, x: i32, y: i32) {
    let Some(slot) = state.entities.cores.iter().position(|core| !core.active) else {
        return;
    };
    let id = state.allocate_id();
    state.entities.cores[slot] = GravityCore {
        active: true,
        burst: false,
        id,
        x,
        y,
        age: 0,
        lifetime: CORE_LIFETIME,
        radius: 5 * Q16_ONE,
    };
}

fn resolve_ship_collision(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.skiff.immunity > 0 {
        return;
    }
    let collision = state.entities.meteors.iter().any(|meteor| {
        meteor.active
            && distance_squared(state.skiff.x, state.skiff.y, meteor.x, meteor.y)
                <= i128::from(SHIP_COLLISION_RADIUS + meteor.size.radius()).pow(2)
    });
    let outside = distance_squared(state.skiff.x, state.skiff.y, 0, 0)
        > i128::from(state.arena.radius).pow(2);
    if collision || outside {
        lose_life(state, events);
    }
}

fn lose_life(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.lives = state.lives.saturating_sub(1);
    state.skiff.x = 0;
    state.skiff.y = 0;
    state.skiff.vx = 0;
    state.skiff.vy = 0;
    state.skiff.immunity = RESPAWN_IMMUNITY;
    state.skiff.respawn = RESPAWN_IMMUNITY;
    state.skiff.buffered_fire = 0;
    state.skiff.buffered_burst = 0;
    events.push(GameEvent::ShipLoss);
    if state.lives == 0 {
        state.mode = GameMode::GameOver;
        state.bot.mode = BotMode::Off;
    }
}

fn update_arena(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.arena.wave_tick = state.arena.wave_tick.saturating_add(1);
    state.arena.radius = (state.arena.radius - state.arena.shrink_rate).max(12 * Q16_ONE);
    let ship_distance = distance_squared(state.skiff.x, state.skiff.y, 0, 0);
    let warning_radius = state.arena.radius - Q16_ONE;
    if !state.arena.warned && ship_distance >= i128::from(warning_radius.max(0)).pow(2) {
        state.arena.warned = true;
        events.push(GameEvent::BoundaryWarning);
    }
}
