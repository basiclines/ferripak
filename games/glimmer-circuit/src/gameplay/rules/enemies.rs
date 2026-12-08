use super::{GameEvent, GameEventKind, GameState, push};
use crate::gameplay::{
    entities::{COLLISION_RADIUS, HUNTER_STEP, HunterBehavior, NEAR_MISS_RADIUS, Position},
    physics::{self, COLLISION_GRACE_TICKS, WARDEN_RECOIL_TICKS},
    stages::{self, MAX_HUNTERS, shortest_direction},
    state::GameMode,
};

pub(super) fn update_hunters(state: &mut GameState, events: &mut Vec<GameEvent>) {
    for index in 0..usize::from(state.hunter_count).min(MAX_HUNTERS) {
        let hunter = state.hunters[index];
        if state.warden_plates > 0 && index + 1 == usize::from(state.hunter_count) {
            if state.hunters[index].decision_timer > 0 {
                state.hunters[index].decision_timer -= 1;
                continue;
            }
        }
        if state.hunters[index].decision_timer > 0 {
            state.hunters[index].decision_timer -= 1;
        }
        let target = hunter_target(state, index);
        let direction = shortest_direction(
            &state.board,
            stages::nearest_tile(hunter.position),
            stages::nearest_tile(target),
            (state.wave_seed as usize + index) % 4,
        );
        let Some(direction) = direction else {
            continue;
        };
        let mut speed = HUNTER_STEP + i32::from(state.stage.saturating_sub(1).min(10)) * 8;
        let ribbon = state.ribbon;
        let already_lured = ribbon
            .is_some_and(|ribbon| physics::within_tiles(hunter.position, ribbon.endpoint(), 4));
        if already_lured {
            speed = speed * 4 / 5;
        }
        let next_position = physics::move_position(&state.board, hunter.position, direction, speed);
        state.hunters[index].position = next_position;
        if !already_lured
            && ribbon
                .is_some_and(|ribbon| physics::within_tiles(next_position, ribbon.endpoint(), 4))
        {
            push(
                events,
                GameEventKind::HunterRedirected,
                state,
                index as u8,
                0,
            );
        }
    }
}

fn hunter_target(state: &GameState, index: usize) -> Position {
    if let Some(ribbon) = state.ribbon {
        if physics::within_tiles(state.hunters[index].position, ribbon.endpoint(), 4) {
            return ribbon.endpoint();
        }
    }
    match state.hunters[index].behavior {
        HunterBehavior::Seeker => state.player_position,
        HunterBehavior::Gardener => state
            .lights
            .iter()
            .filter(|light| !light.collected)
            .min_by_key(|light| {
                state.hunters[index]
                    .position
                    .distance_squared(light.position)
            })
            .map_or(state.player_position, |light| light.position),
        HunterBehavior::Cutoff => {
            let predicted = state.player_heading.moved(state.player_position, 2);
            if state
                .board
                .is_wall(predicted.tile_xy().0, predicted.tile_xy().1)
            {
                state.player_position
            } else {
                predicted
            }
        }
        HunterBehavior::Gatekeeper => state.gate_position,
    }
}

pub(super) fn update_warden(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.warden_plates == 0 {
        return;
    }
    state.warden_phase_timer = state.warden_phase_timer.saturating_add(1);
    if state.warden_phase_timer >= 75 {
        state.warden_phase_timer = 0;
    }
    if state.warden_phase_timer == 1 {
        push(events, GameEventKind::WardenTelegraph, state, 0, 0);
    }
    let phase = u8::from(state.warden_phase_timer >= 30);
    if phase != state.warden_phase {
        state.warden_phase = phase;
        if phase == 0 {
            push(events, GameEventKind::WardenTelegraph, state, 0, 0);
        }
    }
}

pub(super) fn check_contacts(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    if state.collision_grace > 0 {
        state.collision_grace -= 1;
        return;
    }
    for index in 0..usize::from(state.hunter_count).min(MAX_HUNTERS) {
        let hunter_position = state.hunters[index].position;
        if !physics::distance_within(state.player_position, hunter_position, COLLISION_RADIUS) {
            if state.hunters[index].decision_timer == 0
                && physics::distance_within(
                    state.player_position,
                    hunter_position,
                    NEAR_MISS_RADIUS,
                )
            {
                state.hunters[index].decision_timer = 90;
                if !attract {
                    state.score = state.score.saturating_add(150);
                    state.best_score = state.best_score.max(state.score);
                }
                push(
                    events,
                    GameEventKind::NearMiss,
                    state,
                    index as u8,
                    state.score,
                );
            }
            continue;
        }
        if is_warden(state, index) && state.hunters[index].decision_timer > 0 {
            continue;
        }
        if is_warden(state, index) && tag_warden(state, index, events) {
            continue;
        }
        if attract {
            state.player_position = Position::tile(1, 1);
            state.collision_grace = COLLISION_GRACE_TICKS;
            push(
                events,
                GameEventKind::Hit,
                state,
                index as u8,
                u32::from(state.hearts),
            );
            push(events, GameEventKind::Respawned, state, index as u8, 0);
            return;
        }
        lose_heart(state, events);
        return;
    }
}

fn is_warden(state: &GameState, index: usize) -> bool {
    state.warden_plates > 0 && index + 1 == usize::from(state.hunter_count)
}

fn tag_warden(state: &mut GameState, index: usize, events: &mut Vec<GameEvent>) -> bool {
    let Some(ribbon) = state.ribbon else {
        return false;
    };
    if state.warden_phase != 1
        || !physics::within_tiles(ribbon.endpoint(), state.hunters[index].position, 2)
    {
        return false;
    }
    state.warden_plates -= 1;
    state.hunters[index].decision_timer = WARDEN_RECOIL_TICKS;
    push(
        events,
        GameEventKind::WardenPlateDisabled,
        state,
        index as u8,
        u32::from(state.warden_plates),
    );
    if state.warden_plates == 0 {
        push(events, GameEventKind::WardenDefeated, state, index as u8, 0);
    }
    true
}

pub(super) fn lose_heart(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.hearts = state.hearts.saturating_sub(1);
    state.combo = 1;
    state.buffered_direction = None;
    state.player_position = Position::tile(1, 1);
    state.collision_grace = COLLISION_GRACE_TICKS;
    push(
        events,
        GameEventKind::Hit,
        state,
        0,
        u32::from(state.hearts),
    );
    if state.hearts == 0 {
        state.mode = GameMode::GameOver;
        state.mode_timer = 0;
        push(events, GameEventKind::GameOver, state, 0, state.score);
    } else {
        push(events, GameEventKind::Respawned, state, 0, 0);
    }
}

pub(super) fn tick_ribbon(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let Some(mut ribbon) = state.ribbon else {
        return;
    };
    ribbon.ticks_remaining = ribbon.ticks_remaining.saturating_sub(1);
    if ribbon.ticks_remaining > 0
        && ribbon.ticks_remaining % 30 == 0
        && physics::within_tiles(ribbon.endpoint(), state.gate_position, 1)
        && state.gate.charge < 3
    {
        state.gate.charge += 1;
        state.gate_charges[0] = state.gate.charge;
        push(
            events,
            GameEventKind::GateCharged,
            state,
            0,
            u32::from(state.gate.charge),
        );
    }
    if ribbon.ticks_remaining == 0 {
        state.ribbon = None;
        push(events, GameEventKind::RibbonExpired, state, 0, 0);
    } else {
        state.ribbon = Some(ribbon);
    }
}
