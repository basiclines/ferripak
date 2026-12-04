use crate::gameplay::combat::{advance_enemy_bolts, advance_player_bolts, fire_beam};
use crate::gameplay::entities::Projectile;
use crate::gameplay::physics::{
    ENEMY_BOLT_SPEED_Q8, FRIENDLY_BOLT_SPEED_Q8, Q8_ONE, advance_enemies, advance_interceptor,
    interceptor_x_q8,
};
use crate::gameplay::stages::{attack_interval, next_random, spawn_wave};
use crate::gameplay::state::{
    ENEMY_BOLT_CAPACITY, GameSnapshot, GameState, PLAYER_BOLT_CAPACITY, Polarity,
};

pub const FIRE_INTERVAL_TICKS: u8 = 7;
pub const MAX_FRIENDLY_BOLTS: usize = PLAYER_BOLT_CAPACITY;
pub const MAX_ENEMY_BOLTS: usize = ENEMY_BOLT_CAPACITY;
pub const PHASE_COOLDOWN_TICKS: u8 = 8;
pub(crate) const INVULNERABILITY_TICKS: u8 = 90;
pub const SPAWN_GRACE_TICKS: u8 = 45;
pub const INPUT_BUFFER_TICKS: u8 = 8;
pub(crate) const MATCH_RADIUS_Q8: i32 = 282;
pub const SHIELD_Z_Q8: i16 = -7 * Q8_ONE as i16;
pub(crate) const INTERCEPTOR_Z_Q8: i16 = -8 * Q8_ONE as i16;
pub(crate) const PLAYER_BOLT_LIFETIME: u16 = 90;
const ENEMY_BOLT_LIFETIME: u16 = 180;
const FLAG_FORMATION_LEFT_TO_RIGHT: u8 = 1;
const FLAG_LEADER_CLEAR: u8 = 2;
const FLAG_RECORDING: u8 = 4;
const PHASE_BUFFER_TOGGLE: u8 = 1;
const PHASE_BUFFER_SOLAR: u8 = 2;
const PHASE_BUFFER_VOID: u8 = 3;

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
                snapshot.wave as u32,
            ));
            if snapshot.wave == crate::gameplay::stages::LEADER_WAVE {
                events.push(event(
                    snapshot,
                    GameEventKind::LeaderEntered,
                    snapshot.stage as u32,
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
        snapshot.state_timer = snapshot.state_timer.saturating_sub(1);
        if input.confirm || snapshot.state_timer == 0 {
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

    if snapshot.launch_buffer > 0 && snapshot.fire_cooldown == 0 {
        if fire_primary(snapshot) {
            snapshot.launch_buffer = 0;
            snapshot.fire_cooldown = FIRE_INTERVAL_TICKS;
            events.push(event(snapshot, GameEventKind::ShotFired, 0));
        }
    }
    if snapshot.beam_buffer > 0 && snapshot.beam_charge >= 100 {
        fire_beam(snapshot, events);
    }

    advance_enemies(snapshot);
    fire_enemy_bolt(snapshot);
    advance_player_bolts(snapshot, events);
    advance_enemy_bolts(snapshot, events);
    update_combo(snapshot);
    if snapshot.invulnerability > 0 && !spawn_grace_started {
        snapshot.invulnerability -= 1;
    }
    if snapshot.beam_charge > 0 && snapshot.tick % 120 == 0 {
        snapshot.beam_charge -= 1;
    }
    finish_wave_if_cleared(snapshot, events);
}

fn tick_cooldowns(snapshot: &mut GameSnapshot) {
    snapshot.fire_cooldown = snapshot.fire_cooldown.saturating_sub(1);
    snapshot.phase_cooldown = snapshot.phase_cooldown.saturating_sub(1);
}

fn buffer_transition_inputs(snapshot: &mut GameSnapshot, input: InputFrame) {
    if input.fire || input.confirm {
        snapshot.launch_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.launch_buffer = snapshot.launch_buffer.saturating_sub(1);
    }
    if input.beam {
        snapshot.beam_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.beam_buffer = snapshot.beam_buffer.saturating_sub(1);
    }
    update_phase_buffer(snapshot, input);
}

fn buffered_input(input: InputFrame) -> InputFrame {
    InputFrame {
        fire: input.fire,
        phase_toggle: false,
        select_void: false,
        select_solar: false,
        beam: false,
        ..input
    }
}

fn update_input_buffers(snapshot: &mut GameSnapshot, input: InputFrame) {
    if input.fire {
        snapshot.launch_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.launch_buffer = snapshot.launch_buffer.saturating_sub(1);
    }
    if input.beam {
        snapshot.beam_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.beam_buffer = snapshot.beam_buffer.saturating_sub(1);
    }
    update_phase_buffer(snapshot, input);
}

fn update_phase_buffer(snapshot: &mut GameSnapshot, input: InputFrame) {
    snapshot.phase_buffer = if input.phase_toggle {
        PHASE_BUFFER_TOGGLE * INPUT_BUFFER_TICKS
    } else if input.select_solar {
        PHASE_BUFFER_SOLAR * INPUT_BUFFER_TICKS
    } else if input.select_void {
        PHASE_BUFFER_VOID * INPUT_BUFFER_TICKS
    } else {
        decay_phase_buffer(snapshot.phase_buffer)
    };
}

fn decay_phase_buffer(buffer: u8) -> u8 {
    if buffer == 0 || (buffer - 1) % INPUT_BUFFER_TICKS == 0 {
        0
    } else {
        buffer - 1
    }
}

fn apply_phase_input(snapshot: &mut GameSnapshot, input: InputFrame, events: &mut Vec<GameEvent>) {
    let pending = if input.phase_toggle {
        PHASE_BUFFER_TOGGLE
    } else if input.select_solar {
        PHASE_BUFFER_SOLAR
    } else if input.select_void {
        PHASE_BUFFER_VOID
    } else if snapshot.phase_buffer > 0 {
        (snapshot.phase_buffer - 1) / INPUT_BUFFER_TICKS + 1
    } else {
        0
    };
    if pending == 0 || snapshot.phase_cooldown > 0 {
        return;
    }
    let target = match pending {
        1 => snapshot.polarity.opposite(),
        2 => Polarity::Solar,
        3 => Polarity::Void,
        _ => return,
    };
    snapshot.phase_buffer = 0;
    if snapshot.polarity != target {
        snapshot.polarity = target;
        snapshot.phase_cooldown = PHASE_COOLDOWN_TICKS;
        events.push(event(
            snapshot,
            GameEventKind::PhaseChanged,
            target.to_byte() as u32,
        ));
    }
}

fn fire_primary(snapshot: &mut GameSnapshot) -> bool {
    let x_q8 = interceptor_x_q8(snapshot);
    let polarity = snapshot.polarity;
    let Some(slot) = snapshot.player_bolts.iter_mut().find(|bolt| !bolt.active) else {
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
    let Some(slot) = snapshot.enemy_bolts.iter_mut().find(|bolt| !bolt.active) else {
        return;
    };
    *slot = Projectile {
        active: true,
        polarity,
        x_q8: enemy.x_q8,
        z_q8: enemy.z_q8,
        vx_q8: (dx / 40).clamp(-18, 18) as i16,
        vz_q8: -ENEMY_BOLT_SPEED_Q8,
        lifetime: ENEMY_BOLT_LIFETIME,
    };
}

fn update_combo(snapshot: &mut GameSnapshot) {
    if snapshot.combo_age < 90 {
        snapshot.combo_age += 1;
    } else {
        snapshot.combo_multiplier = 1;
    }
}

fn finish_wave_if_cleared(snapshot: &mut GameSnapshot, events: &mut Vec<GameEvent>) {
    if snapshot.state != GameState::Playing || snapshot.active_enemy_count() > 0 {
        return;
    }
    let is_leader = snapshot.wave == crate::gameplay::stages::LEADER_WAVE;
    snapshot.leader_clear = is_leader;
    snapshot.state = GameState::StageClear;
    snapshot.state_timer = if is_leader { 150 } else { 60 };
    let bonus = snapshot.shield_integrity() * 10 + u32::from(snapshot.lives) * 100;
    snapshot.score = snapshot.score.saturating_add(bonus);
    snapshot.best_score = snapshot.best_score.max(snapshot.score);
    events.push(event(snapshot, GameEventKind::WaveCleared, bonus));
    if is_leader {
        repair_shield(snapshot, 3);
        events.push(event(
            snapshot,
            GameEventKind::StageCleared,
            snapshot.stage as u32,
        ));
    }
}

fn repair_shield(snapshot: &mut GameSnapshot, points: u8) {
    let mut remaining = points;
    for cell in &mut snapshot.shield {
        let repair = (2 - *cell).min(remaining);
        *cell += repair;
        remaining -= repair;
        if remaining == 0 {
            break;
        }
    }
}

fn begin_next_wave(snapshot: &mut GameSnapshot, events: &mut Vec<GameEvent>) {
    if snapshot.leader_clear {
        snapshot.stage = snapshot.stage.saturating_add(1);
        snapshot.wave = 1;
    } else {
        snapshot.wave = snapshot.wave.saturating_add(1).min(4);
    }
    snapshot.leader_clear = false;
    snapshot.state = GameState::Playing;
    snapshot.state_timer = 0;
    snapshot.invulnerability = SPAWN_GRACE_TICKS;
    snapshot.fire_cooldown = 0;
    spawn_wave(snapshot);
    events.push(event(
        snapshot,
        GameEventKind::WaveStarted,
        snapshot.wave as u32,
    ));
    if snapshot.wave == crate::gameplay::stages::LEADER_WAVE {
        events.push(event(
            snapshot,
            GameEventKind::LeaderEntered,
            snapshot.stage as u32,
        ));
    }
}

fn start_run(snapshot: &mut GameSnapshot) {
    let best_score = snapshot.best_score;
    let title_buffers = (snapshot.state == GameState::Title).then_some((
        snapshot.launch_buffer,
        snapshot.beam_buffer,
        snapshot.phase_buffer,
    ));
    *snapshot = GameSnapshot::new_run(best_score);
    if let Some((launch, beam, phase)) = title_buffers {
        snapshot.launch_buffer = launch;
        snapshot.beam_buffer = beam;
        snapshot.phase_buffer = phase;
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
    (if snapshot.formation_left_to_right {
        FLAG_FORMATION_LEFT_TO_RIGHT
    } else {
        0
    }) | (if snapshot.leader_clear {
        FLAG_LEADER_CLEAR
    } else {
        0
    }) | (if snapshot.recording {
        FLAG_RECORDING
    } else {
        0
    }) | ((snapshot.phase_buffer & 0x1f) << 3)
}

pub(crate) const fn decoded_flags(flags: u8) -> (bool, bool, bool, u8) {
    (
        flags & FLAG_FORMATION_LEFT_TO_RIGHT != 0,
        flags & FLAG_LEADER_CLEAR != 0,
        flags & FLAG_RECORDING != 0,
        flags >> 3,
    )
}
