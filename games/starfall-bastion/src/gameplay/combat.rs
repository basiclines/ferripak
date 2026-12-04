use crate::gameplay::entities::{Enemy, EnemyKind, Projectile};
use crate::gameplay::physics::{
    ARENA_Z_MAX_Q8, Q8_ONE, RAIL_LIMIT_Q8, clamp_q8_x, interceptor_x_q8,
};
use crate::gameplay::rules::{
    BEAM_TRAVEL_TICKS, GameEventKind, GameEvents, INTERCEPTOR_CONTACT_RADIUS_Q8, INTERCEPTOR_Z_Q8,
    INVULNERABILITY_TICKS, SHIELD_ROW_SPACING_Q8, SHIELD_Z_Q8, event,
};
use crate::gameplay::state::{
    BASE_COMBO_MULTIPLIER, COMBO_WINDOW_TICKS, GameSnapshot, GameState, MAX_BEAM_CHARGE,
    MAX_COMBO_MULTIPLIER, SHIELD_COLUMNS, SHIELD_ROWS,
};

const ENEMY_HIT_RADIUS_Q8: i32 = 180;
const ENEMY_HIT_DEPTH_RADIUS_Q8: i32 = 150;
const INTERCEPTOR_HIT_DEPTH_RADIUS_Q8: i32 = 70;
pub(crate) const BEAM_HALF_WIDTH_Q8: i32 = 154;
pub(crate) const BEAM_WIDTH_Q8: i32 = 2 * BEAM_HALF_WIDTH_Q8;
const FORMATION_KILL_POINTS: u32 = 10;
const DIVING_KILL_POINTS: u32 = 20;
const BULWARK_KILL_POINTS: u32 = 20;
const LEADER_SEGMENT_POINTS: u32 = 100;
const MATCHING_ABSORPTION_CHARGE: u8 = 12;
const BEAM_KILL_REWARD_POINTS: u32 = 12;

pub(crate) fn advance_player_bolts(snapshot: &mut GameSnapshot, events: &mut GameEvents) -> bool {
    let mut missed_shot = false;
    for bolt_index in 0..snapshot.entities.player_bolts.len() {
        if !snapshot.entities.player_bolts[bolt_index].active {
            continue;
        }
        let bolt = &mut snapshot.entities.player_bolts[bolt_index];
        bolt.x_q8 = clamp_q8_x(i32::from(bolt.x_q8) + i32::from(bolt.vx_q8));
        bolt.z_q8 = bolt.z_q8.saturating_add(bolt.vz_q8);
        bolt.lifetime = bolt.lifetime.saturating_sub(1);
        if bolt.lifetime == 0 || bolt.z_q8 > ARENA_Z_MAX_Q8 {
            snapshot.entities.player_bolts[bolt_index] = Projectile::default();
            snapshot.combat.combo_multiplier = 1;
            snapshot.combat.combo_age = 0;
            missed_shot = true;
            continue;
        }
        if let Some(enemy_index) = snapshot.entities.enemies.iter().position(|enemy| {
            enemy.active
                && (i32::from(enemy.x_q8) - i32::from(bolt.x_q8)).abs() <= ENEMY_HIT_RADIUS_Q8
                && (i32::from(enemy.z_q8) - i32::from(bolt.z_q8)).abs() <= ENEMY_HIT_DEPTH_RADIUS_Q8
        }) {
            hit_enemy(snapshot, enemy_index, events);
            snapshot.entities.player_bolts[bolt_index] = Projectile::default();
        }
    }
    missed_shot
}

fn hit_enemy(snapshot: &mut GameSnapshot, index: usize, events: &mut GameEvents) {
    let enemy = &mut snapshot.entities.enemies[index];
    enemy.hit_points = enemy.hit_points.saturating_sub(1);
    let remaining = enemy.hit_points;
    let kind = enemy.kind;
    let diving = enemy.diving;
    events.push(event(snapshot, GameEventKind::EnemyHit, remaining as u32));
    if remaining != 0 {
        return;
    }
    let points = match (kind, diving) {
        (EnemyKind::Leader, _) => LEADER_SEGMENT_POINTS,
        (_, true) => DIVING_KILL_POINTS,
        (EnemyKind::Prism | EnemyKind::Needle, false) => FORMATION_KILL_POINTS,
        (EnemyKind::Bulwark, false) => BULWARK_KILL_POINTS,
    };
    snapshot.entities.enemies[index] = Enemy::default();
    award_kill(snapshot, points, events, GameEventKind::EnemyKilled);
}

pub(crate) fn advance_enemy_bolts(snapshot: &mut GameSnapshot, events: &mut GameEvents) -> bool {
    let mut charge_gained = false;
    for bolt_index in 0..snapshot.entities.enemy_bolts.len() {
        if !snapshot.entities.enemy_bolts[bolt_index].active {
            continue;
        }
        let (old_z, new_z) = {
            let bolt = &mut snapshot.entities.enemy_bolts[bolt_index];
            let old_z = bolt.z_q8;
            bolt.x_q8 = clamp_q8_x(i32::from(bolt.x_q8) + i32::from(bolt.vx_q8));
            bolt.z_q8 = bolt.z_q8.saturating_add(bolt.vz_q8);
            bolt.lifetime = bolt.lifetime.saturating_sub(1);
            (old_z, bolt.z_q8)
        };
        let crossed_shield = old_z > SHIELD_Z_Q8 && new_z <= SHIELD_Z_Q8;
        if crossed_shield {
            let previous_charge = snapshot.player.beam_charge;
            if handle_interceptor_contact(snapshot, bolt_index, events) {
                charge_gained |= snapshot.player.beam_charge > previous_charge;
                continue;
            }
        }
        if hit_shield(snapshot, bolt_index, old_z, new_z, events) {
            continue;
        }
        let bolt = snapshot.entities.enemy_bolts[bolt_index];
        if (i32::from(bolt.z_q8) - i32::from(INTERCEPTOR_Z_Q8)).abs()
            <= INTERCEPTOR_HIT_DEPTH_RADIUS_Q8
            && (i32::from(bolt.x_q8) - i32::from(interceptor_x_q8(snapshot))).abs()
                <= INTERCEPTOR_CONTACT_RADIUS_Q8
        {
            let previous_charge = snapshot.player.beam_charge;
            handle_interceptor_contact(snapshot, bolt_index, events);
            charge_gained |= snapshot.player.beam_charge > previous_charge;
            continue;
        }
        if snapshot.entities.enemy_bolts[bolt_index].lifetime == 0
            || snapshot.entities.enemy_bolts[bolt_index].z_q8 < INTERCEPTOR_Z_Q8 - 2 * Q8_ONE as i16
        {
            snapshot.entities.enemy_bolts[bolt_index] = Projectile::default();
        }
    }
    charge_gained
}

fn handle_interceptor_contact(
    snapshot: &mut GameSnapshot,
    bolt_index: usize,
    events: &mut GameEvents,
) -> bool {
    let bolt = snapshot.entities.enemy_bolts[bolt_index];
    let dx = i32::from(bolt.x_q8) - i32::from(interceptor_x_q8(snapshot));
    let dz = i32::from(bolt.z_q8) - i32::from(INTERCEPTOR_Z_Q8);
    if dx * dx + dz * dz > INTERCEPTOR_CONTACT_RADIUS_Q8 * INTERCEPTOR_CONTACT_RADIUS_Q8 {
        return false;
    }
    if bolt.polarity == snapshot.player.polarity {
        snapshot.player.beam_charge = snapshot
            .player
            .beam_charge
            .saturating_add(MATCHING_ABSORPTION_CHARGE)
            .min(MAX_BEAM_CHARGE);
        events.push(event(
            snapshot,
            GameEventKind::MatchingAbsorption,
            u32::from(MATCHING_ABSORPTION_CHARGE),
        ));
    } else {
        damage_interceptor(snapshot, events);
    }
    snapshot.entities.enemy_bolts[bolt_index] = Projectile::default();
    true
}

fn hit_shield(
    snapshot: &mut GameSnapshot,
    bolt_index: usize,
    old_z: i16,
    new_z: i16,
    events: &mut GameEvents,
) -> bool {
    let bolt = snapshot.entities.enemy_bolts[bolt_index];
    let column = ((i32::from(bolt.x_q8) + RAIL_LIMIT_Q8) * SHIELD_COLUMNS as i32
        / (2 * RAIL_LIMIT_Q8))
        .clamp(0, SHIELD_COLUMNS as i32 - 1) as usize;
    for row in 0..SHIELD_ROWS {
        let row_z = SHIELD_Z_Q8 - row as i16 * SHIELD_ROW_SPACING_Q8;
        if old_z <= row_z || new_z > row_z {
            continue;
        }
        let cell = row * SHIELD_COLUMNS + column;
        if snapshot.entities.shield[cell] == 0 {
            continue;
        }
        snapshot.entities.shield[cell] -= 1;
        let kind = if snapshot.entities.shield[cell] == 0 {
            GameEventKind::ShieldBroken
        } else {
            GameEventKind::ShieldDamaged
        };
        events.push(event(snapshot, kind, cell as u32));
        snapshot.entities.enemy_bolts[bolt_index] = Projectile::default();
        return true;
    }
    false
}

pub(crate) fn advance_beam(snapshot: &mut GameSnapshot, events: &mut GameEvents) {
    if snapshot.player.beam_ticks_remaining == 0 {
        return;
    }
    snapshot.player.beam_ticks_remaining -= 1;
    if snapshot.player.beam_ticks_remaining > 0 {
        return;
    }
    resolve_beam_impact(snapshot, events);
    snapshot.player.beam_x_q8 = 0;
}

pub(crate) fn fire_beam(snapshot: &mut GameSnapshot, events: &mut GameEvents) {
    snapshot.player.beam_charge = 0;
    snapshot.player.beam_buffer = 0;
    snapshot.player.beam_ticks_remaining = BEAM_TRAVEL_TICKS;
    snapshot.player.beam_x_q8 = interceptor_x_q8(snapshot);
    events.push(event(snapshot, GameEventKind::BeamFired, 0));
}

fn resolve_beam_impact(snapshot: &mut GameSnapshot, events: &mut GameEvents) {
    let x = i32::from(snapshot.player.beam_x_q8);
    let mut kills = 0u32;
    for enemy in &mut snapshot.entities.enemies {
        if enemy.active && (i32::from(enemy.x_q8) - x).abs() <= BEAM_HALF_WIDTH_Q8 {
            enemy.hit_points = enemy.hit_points.saturating_sub(1);
            if enemy.hit_points == 0 {
                *enemy = Enemy::default();
                kills += 1;
            }
        }
    }
    let column = ((x + RAIL_LIMIT_Q8) * SHIELD_COLUMNS as i32 / (2 * RAIL_LIMIT_Q8))
        .clamp(0, SHIELD_COLUMNS as i32 - 1) as usize;
    for row in 0..SHIELD_ROWS {
        snapshot.entities.shield[row * SHIELD_COLUMNS + column] = 0;
    }
    if kills > 0 {
        let points = BEAM_KILL_REWARD_POINTS;
        snapshot.progression.score = snapshot.progression.score.saturating_add(points);
        snapshot.progression.best_score = snapshot
            .progression
            .best_score
            .max(snapshot.progression.score);
        events.push(event(snapshot, GameEventKind::BeamKilled, points));
    }
}

fn award_kill(
    snapshot: &mut GameSnapshot,
    base_points: u32,
    events: &mut GameEvents,
    kind: GameEventKind,
) {
    if snapshot.combat.combo_age > 0 && snapshot.combat.combo_age < COMBO_WINDOW_TICKS {
        snapshot.combat.combo_multiplier = snapshot
            .combat
            .combo_multiplier
            .saturating_add(1)
            .min(MAX_COMBO_MULTIPLIER);
    } else {
        snapshot.combat.combo_multiplier = BASE_COMBO_MULTIPLIER;
    }
    snapshot.combat.combo_age = 0;
    let points = base_points.saturating_mul(u32::from(snapshot.combat.combo_multiplier));
    snapshot.progression.score = snapshot.progression.score.saturating_add(points);
    snapshot.progression.best_score = snapshot
        .progression
        .best_score
        .max(snapshot.progression.score);
    events.push(event(snapshot, kind, points));
}

fn damage_interceptor(snapshot: &mut GameSnapshot, events: &mut GameEvents) {
    if snapshot.player.invulnerability > 0 || snapshot.state != GameState::Playing {
        return;
    }
    snapshot.progression.lives = snapshot.progression.lives.saturating_sub(1);
    snapshot.player.invulnerability = INVULNERABILITY_TICKS;
    events.push(event(
        snapshot,
        GameEventKind::Damaged,
        snapshot.progression.lives as u32,
    ));
    if snapshot.progression.lives == 0 {
        snapshot.state = GameState::GameOver;
        snapshot.progression.best_score = snapshot
            .progression
            .best_score
            .max(snapshot.progression.score);
        events.push(event(
            snapshot,
            GameEventKind::GameOver,
            snapshot.progression.score,
        ));
    }
}
