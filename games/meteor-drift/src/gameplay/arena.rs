use crate::gameplay::physics::{Q16_ONE, distance_squared, wrapped_distance_squared};
use crate::gameplay::tuning::{
    ARENA_RADIUS_MINIMUM, RESPAWN_IMMUNITY_TICKS, SHIP_COLLISION_RADIUS,
};
use crate::gameplay::{BotMode, GameEvent, GameMode, GameState};

pub(crate) fn resolve_ship_collision(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.skiff.immunity > 0 {
        return;
    }
    let collision = state.entities.meteors.iter().any(|meteor| {
        meteor.active
            && wrapped_distance_squared(state.skiff.x, state.skiff.y, meteor.x, meteor.y)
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
    state.skiff.immunity = RESPAWN_IMMUNITY_TICKS;
    state.skiff.respawn = RESPAWN_IMMUNITY_TICKS;
    state.skiff.buffered_fire = 0;
    state.skiff.buffered_burst = 0;
    events.push(GameEvent::ShipLoss);
    if state.lives == 0 {
        state.mode = GameMode::GameOver;
        state.bot.mode = BotMode::Off;
    }
}

pub(crate) fn update_arena(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.arena.wave_tick = state.arena.wave_tick.saturating_add(1);
    state.arena.radius = (state.arena.radius - state.arena.shrink_rate).max(ARENA_RADIUS_MINIMUM);
    let ship_distance = distance_squared(state.skiff.x, state.skiff.y, 0, 0);
    let warning_radius = state.arena.radius - Q16_ONE;
    if !state.arena.warned && ship_distance >= i128::from(warning_radius.max(0)).pow(2) {
        state.arena.warned = true;
        events.push(GameEvent::BoundaryWarning);
    }
}
