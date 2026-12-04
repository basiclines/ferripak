use crate::gameplay::combat::{advance_enemy_bolts, advance_player_bolts, fire_beam};
use crate::gameplay::entities::Projectile;
use crate::gameplay::input::{
    apply_phase_input, buffer_transition_inputs, buffered_input, update_input_buffers,
};
use crate::gameplay::physics::{
    ENEMY_BOLT_SPEED_Q8, FRIENDLY_BOLT_SPEED_Q8, Q8_ONE, advance_enemies, advance_interceptor,
    interceptor_x_q8,
};
use crate::gameplay::stages::{FIRST_WAVE, LEADER_WAVE, attack_interval, next_random, spawn_wave};
use crate::gameplay::state::{
    BASE_COMBO_MULTIPLIER, COMBO_WINDOW_TICKS, ENEMY_BOLT_CAPACITY, GameSnapshot, GameState,
    MAX_BEAM_CHARGE, MAX_SHIELD_INTEGRITY, PLAYER_BOLT_CAPACITY, Polarity,
};

pub const FIRE_INTERVAL_TICKS: u8 = 7;
pub const MAX_FRIENDLY_BOLTS: usize = PLAYER_BOLT_CAPACITY;
pub const MAX_ENEMY_BOLTS: usize = ENEMY_BOLT_CAPACITY;
pub const PHASE_COOLDOWN_TICKS: u8 = 8;
pub(crate) const INVULNERABILITY_TICKS: u8 = 90;
pub const SPAWN_GRACE_TICKS: u8 = 45;
pub const INPUT_BUFFER_TICKS: u8 = 8;
pub(crate) const INTERCEPTOR_CONTACT_RADIUS_Q8: i32 = 282;
pub const SHIELD_Z_Q8: i16 = -7 * Q8_ONE as i16;
pub const SHIELD_ROW_SPACING_Q8: i16 = 48;
pub(crate) const INTERCEPTOR_Z_Q8: i16 = -8 * Q8_ONE as i16;
pub(crate) const PLAYER_BOLT_LIFETIME: u16 = 90;
const ENEMY_BOLT_LIFETIME: u16 = 180;
const ENEMY_BOLT_AIM_LEAD_TICKS: i32 = 40;
const ENEMY_BOLT_MAX_HORIZONTAL_SPEED_Q8: i32 = 18;
pub(crate) const CHARGE_DECAY_INTERVAL_TICKS: u32 = 120;
pub(crate) const STANDARD_WAVE_CLEAR_TICKS: u16 = 60;
pub(crate) const LEADER_STAGE_CLEAR_TICKS: u16 = 150;
const SHIELD_CLEAR_BONUS_PER_INTEGRITY: u32 = 10;
const LIFE_CLEAR_BONUS_POINTS: u32 = 100;
const LEADER_CLEAR_SHIELD_REPAIR_POINTS: u8 = 3;
const FLAG_FORMATION_LEFT_TO_RIGHT: u8 = 1;
const FLAG_LEADER_CLEAR: u8 = 2;
const FLAG_RECORDING: u8 = 4;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub move_x: i8,
    pub fire: bool,
    pub phase_toggle: bool,
    pub select_void: bool,
    pub select_solar: bool,
    pub beam: bool,
    pub start: bool,
    pub confirm: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameEventKind {
    #[default]
    TickAdvanced,
    Started,
    WaveStarted,
    LeaderEntered,
    Paused,
    Resumed,
    ShotFired,
    EnemyHit,
    EnemyKilled,
    MatchingAbsorption,
    ShieldDamaged,
    ShieldBroken,
    PhaseChanged,
    BeamFired,
    BeamKilled,
    DiveTelegraph,
    WaveCleared,
    StageCleared,
    Damaged,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameEvent {
    pub kind: GameEventKind,
    pub tick: u32,
    pub value: u32,
}

pub fn advance(snapshot: &mut GameSnapshot, input: InputFrame) -> Vec<GameEvent> {
    let mut events = Vec::new();
    if snapshot.state == GameState::Paused {
        if input.start {
            snapshot.state = snapshot.paused_from;
            events.push(event(snapshot, GameEventKind::Resumed, 0));
        }
        return events;
    }

    if snapshot.state == GameState::Playing && input.start {
        snapshot.paused_from = GameState::Playing;
        snapshot.state = GameState::Paused;
        events.push(event(snapshot, GameEventKind::Paused, 0));
        return events;
    }
    if snapshot.state == GameState::StageClear && input.start {
        snapshot.paused_from = GameState::StageClear;
        snapshot.state = GameState::Paused;
        events.push(event(snapshot, GameEventKind::Paused, 0));
        return events;
    }

    if snapshot.state == GameState::Title || snapshot.state == GameState::GameOver {
        if input.start || input.confirm {
            start_run(snapshot);
            buffer_transition_inputs(snapshot, input);
            snapshot.tick = snapshot.tick.wrapping_add(1);
            events.push(event(snapshot, GameEventKind::Started, 0));
            events.push(event(
                snapshot,
                GameEventKind::WaveStarted,
                snapshot.progression.wave as u32,
            ));
            if snapshot.progression.wave == LEADER_WAVE {
                events.push(event(
                    snapshot,
                    GameEventKind::LeaderEntered,
                    snapshot.progression.stage as u32,
                ));
            }
            advance_play(snapshot, buffered_input(input), &mut events, false, true);
        } else {
            buffer_transition_inputs(snapshot, input);
        }
        return events;
    }
    if snapshot.state == GameState::StageClear {
        buffer_transition_inputs(snapshot, input);
        snapshot.tick = snapshot.tick.wrapping_add(1);
        snapshot.progression.state_timer = snapshot.progression.state_timer.saturating_sub(1);
        if input.confirm || snapshot.progression.state_timer == 0 {
            begin_next_wave(snapshot, &mut events);
            advance_play(snapshot, buffered_input(input), &mut events, true, true);
        }
        events.insert(0, event(snapshot, GameEventKind::TickAdvanced, 0));
        return events;
    }

    snapshot.tick = snapshot.tick.wrapping_add(1);
    events.push(event(snapshot, GameEventKind::TickAdvanced, 0));
    advance_play(snapshot, input, &mut events, false, false);
    events
}

fn advance_play(
    snapshot: &mut GameSnapshot,
    input: InputFrame,
    events: &mut Vec<GameEvent>,
    spawn_grace_started: bool,
    buffers_updated: bool,
) {
    tick_cooldowns(snapshot);
    if !buffers_updated {
        update_input_buffers(snapshot, input);
    }
    apply_phase_input(snapshot, input, events);
    advance_interceptor(snapshot, input.move_x);

    if snapshot.player.launch_buffer > 0 && snapshot.player.fire_cooldown == 0 {
        if fire_primary(snapshot) {
            snapshot.player.launch_buffer = 0;
            snapshot.player.fire_cooldown = FIRE_INTERVAL_TICKS;
            events.push(event(snapshot, GameEventKind::ShotFired, 0));
        }
    }
    if snapshot.player.beam_buffer > 0 && snapshot.player.beam_charge >= MAX_BEAM_CHARGE {
        fire_beam(snapshot, events);
    }

    advance_enemies(snapshot);
    fire_enemy_bolt(snapshot);
    let missed_shot = advance_player_bolts(snapshot, events);
    let charge_gained = advance_enemy_bolts(snapshot, events);
    let enemy_killed = events
        .iter()
        .any(|event| event.kind == GameEventKind::EnemyKilled);
    update_combo(snapshot, missed_shot, enemy_killed);
    if snapshot.player.invulnerability > 0 && !spawn_grace_started {
        snapshot.player.invulnerability -= 1;
    }
    if snapshot.player.beam_charge > 0
        && snapshot.tick % CHARGE_DECAY_INTERVAL_TICKS == 0
        && !charge_gained
    {
        snapshot.player.beam_charge -= 1;
    }
    finish_wave_if_cleared(snapshot, events);
}

fn tick_cooldowns(snapshot: &mut GameSnapshot) {
    snapshot.player.fire_cooldown = snapshot.player.fire_cooldown.saturating_sub(1);
    snapshot.player.phase_cooldown = snapshot.player.phase_cooldown.saturating_sub(1);
}

fn fire_primary(snapshot: &mut GameSnapshot) -> bool {
    let x_q8 = interceptor_x_q8(snapshot);
    let polarity = snapshot.player.polarity;
    let Some(slot) = snapshot
        .entities
        .player_bolts
        .iter_mut()
        .find(|bolt| !bolt.active)
    else {
        return false;
    };
    *slot = Projectile {
        active: true,
        polarity,
        x_q8,
        z_q8: INTERCEPTOR_Z_Q8,
        vz_q8: FRIENDLY_BOLT_SPEED_Q8,
        lifetime: PLAYER_BOLT_LIFETIME,
        ..Projectile::default()
    };
    true
}

fn fire_enemy_bolt(snapshot: &mut GameSnapshot) {
    if snapshot.tick % attack_interval(snapshot) != 0
        || snapshot.active_enemy_bolt_count() >= MAX_ENEMY_BOLTS
    {
        return;
    }
    let active_count = snapshot.active_enemy_count();
    if active_count == 0 {
        return;
    }
    let selected = (next_random(snapshot) as usize) % active_count;
    let enemy = snapshot
        .entities
        .enemies
        .iter()
        .filter(|enemy| enemy.active)
        .nth(selected)
        .copied()
        .unwrap_or_default();
    let polarity = if next_random(snapshot) & 1 == 0 {
        Polarity::Solar
    } else {
        Polarity::Void
    };
    let target_x = interceptor_x_q8(snapshot);
    let dx = i32::from(target_x - enemy.x_q8);
    let Some(slot) = snapshot
        .entities
        .enemy_bolts
        .iter_mut()
        .find(|bolt| !bolt.active)
    else {
        return;
    };
    *slot = Projectile {
        active: true,
        polarity,
        x_q8: enemy.x_q8,
        z_q8: enemy.z_q8,
        vx_q8: (dx / ENEMY_BOLT_AIM_LEAD_TICKS).clamp(
            -ENEMY_BOLT_MAX_HORIZONTAL_SPEED_Q8,
            ENEMY_BOLT_MAX_HORIZONTAL_SPEED_Q8,
        ) as i16,
        vz_q8: -ENEMY_BOLT_SPEED_Q8,
        lifetime: ENEMY_BOLT_LIFETIME,
    };
}

fn update_combo(snapshot: &mut GameSnapshot, missed_shot: bool, enemy_killed: bool) {
    if missed_shot {
        snapshot.combat.combo_multiplier = BASE_COMBO_MULTIPLIER;
        snapshot.combat.combo_age = 0;
    } else if enemy_killed {
        snapshot.combat.combo_age = 1;
    } else if snapshot.combat.combo_age >= COMBO_WINDOW_TICKS {
        snapshot.combat.combo_multiplier = BASE_COMBO_MULTIPLIER;
        snapshot.combat.combo_age = 0;
    } else if snapshot.combat.combo_age > 0 {
        snapshot.combat.combo_age += 1;
    }
}

fn finish_wave_if_cleared(snapshot: &mut GameSnapshot, events: &mut Vec<GameEvent>) {
    if snapshot.state != GameState::Playing || snapshot.active_enemy_count() > 0 {
        return;
    }
    let is_leader = snapshot.progression.wave == LEADER_WAVE;
    snapshot.progression.leader_clear = is_leader;
    snapshot.state = GameState::StageClear;
    snapshot.progression.state_timer = if is_leader {
        LEADER_STAGE_CLEAR_TICKS
    } else {
        STANDARD_WAVE_CLEAR_TICKS
    };
    let bonus = snapshot.shield_integrity() * SHIELD_CLEAR_BONUS_PER_INTEGRITY
        + u32::from(snapshot.progression.lives) * LIFE_CLEAR_BONUS_POINTS;
    snapshot.progression.score = snapshot.progression.score.saturating_add(bonus);
    snapshot.progression.best_score = snapshot
        .progression
        .best_score
        .max(snapshot.progression.score);
    events.push(event(snapshot, GameEventKind::WaveCleared, bonus));
    if is_leader {
        repair_shield(snapshot, LEADER_CLEAR_SHIELD_REPAIR_POINTS);
        events.push(event(
            snapshot,
            GameEventKind::StageCleared,
            snapshot.progression.stage as u32,
        ));
    }
}

fn repair_shield(snapshot: &mut GameSnapshot, points: u8) {
    let mut remaining = points;
    for cell in &mut snapshot.entities.shield {
        let repair = (MAX_SHIELD_INTEGRITY - *cell).min(remaining);
        *cell += repair;
        remaining -= repair;
        if remaining == 0 {
            break;
        }
    }
}

fn begin_next_wave(snapshot: &mut GameSnapshot, events: &mut Vec<GameEvent>) {
    if snapshot.progression.leader_clear {
        snapshot.progression.stage = snapshot.progression.stage.saturating_add(1);
        snapshot.progression.wave = FIRST_WAVE;
    } else {
        snapshot.progression.wave = snapshot.progression.wave.saturating_add(1).min(LEADER_WAVE);
    }
    snapshot.progression.leader_clear = false;
    snapshot.state = GameState::Playing;
    snapshot.progression.state_timer = 0;
    snapshot.player.invulnerability = SPAWN_GRACE_TICKS;
    snapshot.player.fire_cooldown = 0;
    spawn_wave(snapshot);
    events.push(event(
        snapshot,
        GameEventKind::WaveStarted,
        snapshot.progression.wave as u32,
    ));
    if snapshot.progression.wave == crate::gameplay::stages::LEADER_WAVE {
        events.push(event(
            snapshot,
            GameEventKind::LeaderEntered,
            snapshot.progression.stage as u32,
        ));
    }
}

fn start_run(snapshot: &mut GameSnapshot) {
    let best_score = snapshot.progression.best_score;
    let title_buffers = (snapshot.state == GameState::Title).then_some((
        snapshot.player.launch_buffer,
        snapshot.player.beam_buffer,
        snapshot.player.phase_buffer,
    ));
    *snapshot = GameSnapshot::new_run(best_score);
    if let Some((launch, beam, phase)) = title_buffers {
        snapshot.player.launch_buffer = launch;
        snapshot.player.beam_buffer = beam;
        snapshot.player.phase_buffer = phase;
    }
}

pub(crate) fn event(snapshot: &GameSnapshot, kind: GameEventKind, value: u32) -> GameEvent {
    GameEvent {
        kind,
        tick: snapshot.tick,
        value,
    }
}

pub(crate) const fn encoded_flags(snapshot: &GameSnapshot) -> u8 {
    (if snapshot.formation.formation_left_to_right {
        FLAG_FORMATION_LEFT_TO_RIGHT
    } else {
        0
    }) | (if snapshot.progression.leader_clear {
        FLAG_LEADER_CLEAR
    } else {
        0
    }) | (if snapshot.recording {
        FLAG_RECORDING
    } else {
        0
    }) | ((snapshot.player.phase_buffer & 0x1f) << 3)
}

pub(crate) const fn decoded_flags(flags: u8) -> (bool, bool, bool, u8) {
    (
        flags & FLAG_FORMATION_LEFT_TO_RIGHT != 0,
        flags & FLAG_LEADER_CLEAR != 0,
        flags & FLAG_RECORDING != 0,
        flags >> 3,
    )
}
