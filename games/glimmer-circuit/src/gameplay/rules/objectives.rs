use super::{
    GameEvent, GameEventKind, GameState, INTER_WAVE_TICKS, INTERMISSION_TIMER_BASE, MAX_COMBO,
    MAX_RIBBON_CHARGES, PICKUP_COMBO_TICKS, RIBBON_TICKS, STAGE_CLEAR_TICKS, push,
};
use crate::gameplay::{
    entities::{COLLISION_RADIUS, Ribbon},
    physics,
    stages::DEW_LIGHTS_PER_WAVE,
    state::GameMode,
};

pub(super) fn collect_lights(state: &mut GameState, attract: bool, events: &mut Vec<GameEvent>) {
    for index in 0..DEW_LIGHTS_PER_WAVE {
        if state.objectives.collected_mask & (1_u64 << index) != 0
            || !physics::distance_within(
                state.player.position,
                state.objectives.lights[index].position,
                COLLISION_RADIUS,
            )
        {
            continue;
        }
        if attract {
            state.objectives.combo = 1;
        } else {
            if state.timing.mode_timer == 0 {
                state.objectives.combo = 1;
            } else {
                state.objectives.combo = state.objectives.combo.saturating_add(1).min(MAX_COMBO);
            }
            state.timing.mode_timer = PICKUP_COMBO_TICKS;
            state.run.score = state
                .run
                .score
                .saturating_add(100 * u32::from(state.objectives.combo));
            state.run.best_score = state.run.best_score.max(state.run.score);
        }
        state.mark_collected(index);
        if state.collected_count() % 4 == 0 {
            state.objectives.ribbon_charges = state
                .objectives
                .ribbon_charges
                .saturating_add(1)
                .min(MAX_RIBBON_CHARGES);
        }
        push(
            events,
            GameEventKind::DewCollected,
            state,
            index as u8,
            state.run.score,
        );
        if state.objectives.combo > 1 {
            push(
                events,
                GameEventKind::ComboChanged,
                state,
                0,
                u32::from(state.objectives.combo),
            );
        }
    }
}

pub(super) fn place_ribbon(state: &mut GameState, long: bool, events: &mut Vec<GameEvent>) {
    let cost = if long { 2 } else { 1 };
    if state.objectives.ribbon.is_some() || state.objectives.ribbon_charges < cost {
        return;
    }
    state.objectives.ribbon_charges -= cost;
    state.objectives.ribbon = Some(Ribbon {
        origin: state.player.position,
        heading: state.player.heading,
        length: if long { 4 } else { 2 },
        ticks_remaining: RIBBON_TICKS,
        gate_id: 0,
    });
    push(
        events,
        GameEventKind::RibbonPlaced,
        state,
        u8::from(long),
        u32::from(state.objectives.ribbon_charges),
    );
}

pub(super) fn open_gate(state: &mut GameState, events: &mut Vec<GameEvent>, attract: bool) {
    if !can_open_gate(state) {
        return;
    }
    state.objectives.gate.open = true;
    push(events, GameEventKind::GateOpened, state, 0, 0);
    push(events, GameEventKind::WaveCleared, state, 0, 0);
    if !attract && state.run.wave < 3 {
        state.timing.mode_timer = INTERMISSION_TIMER_BASE + INTER_WAVE_TICKS;
    } else if !attract {
        state.run.mode = GameMode::StageClear;
        state.timing.mode_timer = STAGE_CLEAR_TICKS;
        push(
            events,
            GameEventKind::StageCleared,
            state,
            0,
            u32::from(state.run.stage),
        );
    } else {
        state.timing.mode_timer = INTERMISSION_TIMER_BASE;
    }
}

pub(super) fn can_open_gate(state: &GameState) -> bool {
    state.collected_count() == DEW_LIGHTS_PER_WAVE as u8
        && state.objectives.gate.charge >= 3
        && state.enemies.warden_plates == 0
        && physics::within_tiles(state.player.position, state.objectives.gate_position, 1)
}

pub(super) fn update_combo_timer(state: &mut GameState) {
    if !state.objectives.gate.open && state.timing.mode_timer > 0 {
        state.timing.mode_timer -= 1;
    }
    if state.timing.mode_timer == 0 {
        state.objectives.combo = 1;
    }
}
