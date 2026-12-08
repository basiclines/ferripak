use super::{
    GameEvent, GameEventKind, GameState, NEAR_MISS_COOLDOWN_TICKS, NEAR_MISS_SCORE,
    RIBBON_CHARGE_INTERVAL_TICKS, WARDEN_ATTACK_PHASE_START_TICK, WARDEN_PHASE_CYCLE_TICKS, push,
};
use crate::gameplay::{
    entities::{
        COLLISION_RADIUS, HUNTER_STEP, HunterBehavior, NEAR_MISS_RADIUS, Position,
        WARDEN_RECOIL_FLAG,
    },
    physics::{self, COLLISION_GRACE_TICKS, WARDEN_RECOIL_TICKS},
    stages::{self, MAX_HUNTERS, shortest_direction},
    state::GameMode,
};

pub(super) fn update_hunters(state: &mut GameState, events: &mut Vec<GameEvent>) {
    for index in 0..usize::from(state.enemies.hunter_count).min(MAX_HUNTERS) {
        let hunter = state.enemies.hunters[index];
        let is_warden =
            state.enemies.warden_plates > 0 && index + 1 == usize::from(state.enemies.hunter_count);
        if is_warden && hunter.decision_timer & WARDEN_RECOIL_FLAG != 0 {
            let remaining = hunter.decision_timer & !WARDEN_RECOIL_FLAG;
            state.enemies.hunters[index].decision_timer = if remaining <= 1 {
                0
            } else {
                WARDEN_RECOIL_FLAG | (remaining - 1)
            };
            continue;
        }
        if state.enemies.hunters[index].decision_timer > 0 {
            state.enemies.hunters[index].decision_timer -= 1;
        }
        let target = if is_warden {
            state.player.position
        } else {
            hunter_target(state, index)
        };
        let direction = shortest_direction(
            &state.world.board,
            stages::nearest_tile(hunter.position),
            stages::nearest_tile(target),
            (state.world.wave_seed as usize + index) % 4,
        );
        let Some(direction) = direction else {
            continue;
        };
        let mut speed = HUNTER_STEP + i32::from(state.run.stage.saturating_sub(1).min(10)) * 8;
        let ribbon = state.objectives.ribbon;
        let already_lured = ribbon
            .is_some_and(|ribbon| physics::within_tiles(hunter.position, ribbon.endpoint(), 4));
        if already_lured {
            speed = speed * 4 / 5;
        }
        let next_position =
            physics::move_position(&state.world.board, hunter.position, direction, speed);
        state.enemies.hunters[index].position = next_position;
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
    if let Some(ribbon) = state.objectives.ribbon {
        if physics::within_tiles(state.enemies.hunters[index].position, ribbon.endpoint(), 4) {
            return ribbon.endpoint();
        }
    }
    match state.enemies.hunters[index].behavior {
        HunterBehavior::Seeker => state.player.position,
        HunterBehavior::Gardener => state
            .objectives
            .lights
            .iter()
            .filter(|light| !light.collected)
            .min_by_key(|light| {
                state.enemies.hunters[index]
                    .position
                    .distance_squared(light.position)
            })
            .map_or(state.player.position, |light| light.position),
        HunterBehavior::Cutoff => {
            let predicted = state.player.heading.moved(state.player.position, 2);
            if state
                .world
                .board
                .is_wall(predicted.tile_xy().0, predicted.tile_xy().1)
            {
                state.player.position
            } else {
                predicted
            }
        }
        HunterBehavior::Gatekeeper => state.objectives.gate_position,
    }
}

pub(super) fn update_warden(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.enemies.warden_plates == 0 {
        return;
    }
    state.enemies.warden_phase_timer = state.enemies.warden_phase_timer.saturating_add(1);
    if state.enemies.warden_phase_timer >= WARDEN_PHASE_CYCLE_TICKS {
        state.enemies.warden_phase_timer = 0;
    }
    if state.enemies.warden_phase_timer == 1 {
        push(events, GameEventKind::WardenTelegraph, state, 0, 0);
    }
    let phase = u8::from(state.enemies.warden_phase_timer >= WARDEN_ATTACK_PHASE_START_TICK);
    if phase != state.enemies.warden_phase {
        state.enemies.warden_phase = phase;
        if phase == 0 {
            push(events, GameEventKind::WardenTelegraph, state, 0, 0);
        }
    }
}

pub(super) fn check_contacts(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    if state.player.collision_grace > 0 {
        state.player.collision_grace -= 1;
        return;
    }
    for index in 0..usize::from(state.enemies.hunter_count).min(MAX_HUNTERS) {
        let hunter_position = state.enemies.hunters[index].position;
        if !physics::distance_within(state.player.position, hunter_position, COLLISION_RADIUS) {
            if state.enemies.hunters[index].decision_timer == 0
                && physics::distance_within(
                    state.player.position,
                    hunter_position,
                    NEAR_MISS_RADIUS,
                )
            {
                state.enemies.hunters[index].decision_timer = NEAR_MISS_COOLDOWN_TICKS;
                if !attract {
                    state.run.score = state.run.score.saturating_add(NEAR_MISS_SCORE);
                    state.run.best_score = state.run.best_score.max(state.run.score);
                }
                push(
                    events,
                    GameEventKind::NearMiss,
                    state,
                    index as u8,
                    state.run.score,
                );
            }
            continue;
        }
        if is_warden(state, index)
            && state.enemies.hunters[index].decision_timer & WARDEN_RECOIL_FLAG != 0
        {
            continue;
        }
        if is_warden(state, index) && tag_warden(state, index, events) {
            continue;
        }
        if attract {
            state.player.position = Position::tile(1, 1);
            state.player.collision_grace = COLLISION_GRACE_TICKS;
            push(
                events,
                GameEventKind::Hit,
                state,
                index as u8,
                u32::from(state.player.hearts),
            );
            push(events, GameEventKind::Respawned, state, index as u8, 0);
            return;
        }
        lose_heart(state, events);
        return;
    }
}

fn is_warden(state: &GameState, index: usize) -> bool {
    state.enemies.warden_plates > 0 && index + 1 == usize::from(state.enemies.hunter_count)
}

fn tag_warden(state: &mut GameState, index: usize, events: &mut Vec<GameEvent>) -> bool {
    let Some(ribbon) = state.objectives.ribbon else {
        return false;
    };
    if state.enemies.warden_phase != 1
        || !physics::within_tiles(ribbon.endpoint(), state.enemies.hunters[index].position, 2)
    {
        return false;
    }
    state.enemies.warden_plates -= 1;
    state.enemies.hunters[index].decision_timer = WARDEN_RECOIL_FLAG | WARDEN_RECOIL_TICKS;
    push(
        events,
        GameEventKind::WardenPlateDisabled,
        state,
        index as u8,
        u32::from(state.enemies.warden_plates),
    );
    if state.enemies.warden_plates == 0 {
        state.enemies.hunters[index].decision_timer = 0;
        push(events, GameEventKind::WardenDefeated, state, index as u8, 0);
    }
    true
}

pub(super) fn lose_heart(state: &mut GameState, events: &mut Vec<GameEvent>) {
    state.player.hearts = state.player.hearts.saturating_sub(1);
    state.objectives.combo = 1;
    state.input.buffered_direction = None;
    state.player.position = Position::tile(1, 1);
    state.player.collision_grace = COLLISION_GRACE_TICKS;
    push(
        events,
        GameEventKind::Hit,
        state,
        0,
        u32::from(state.player.hearts),
    );
    if state.player.hearts == 0 {
        state.run.mode = GameMode::GameOver;
        state.timing.mode_timer = 0;
        push(events, GameEventKind::GameOver, state, 0, state.run.score);
    } else {
        push(events, GameEventKind::Respawned, state, 0, 0);
    }
}

pub(super) fn tick_ribbon(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let Some(mut ribbon) = state.objectives.ribbon else {
        return;
    };
    ribbon.ticks_remaining = ribbon.ticks_remaining.saturating_sub(1);
    if ribbon.ticks_remaining > 0
        && ribbon.ticks_remaining % RIBBON_CHARGE_INTERVAL_TICKS == 0
        && physics::within_tiles(ribbon.endpoint(), state.objectives.gate_position, 1)
        && state.objectives.gate.charge < 3
    {
        state.objectives.gate.charge += 1;
        state.objectives.gate_charges[0] = state.objectives.gate.charge;
        push(
            events,
            GameEventKind::GateCharged,
            state,
            0,
            u32::from(state.objectives.gate.charge),
        );
    }
    if ribbon.ticks_remaining == 0 {
        state.objectives.ribbon = None;
        push(events, GameEventKind::RibbonExpired, state, 0, 0);
    } else {
        state.objectives.ribbon = Some(ribbon);
    }
}
