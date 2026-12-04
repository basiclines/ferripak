use crate::gameplay::entities::{Enemy, EnemyKind, Projectile};
use crate::gameplay::physics::{Q8_ONE, clamp_q8_x, interceptor_x_q8};
use crate::gameplay::rules::{
    GameEvent, GameEventKind, INTERCEPTOR_Z_Q8, INVULNERABILITY_TICKS, MATCH_RADIUS_Q8,
    SHIELD_ROW_SPACING_Q8, SHIELD_Z_Q8, event,
};
use crate::gameplay::state::{
    COMBO_WINDOW_TICKS, GameSnapshot, GameState, SHIELD_COLUMNS, SHIELD_ROWS,
};

const PLAYER_HIT_RADIUS_Q8: i32 = 282;
const ENEMY_HIT_RADIUS_Q8: i32 = 180;
const BEAM_HALF_WIDTH_Q8: i32 = 154;

pub(crate) fn advance_player_bolts(
    snapshot: &mut GameSnapshot,
    events: &mut Vec<GameEvent>,
) -> bool {
    let mut missed_shot = false;
    for bolt_index in 0..snapshot.entities.player_bolts.len() {
        if !snapshot.entities.player_bolts[bolt_index].active {
            continue;
        }
        let bolt = &mut snapshot.entities.player_bolts[bolt_index];
        bolt.x_q8 = clamp_q8_x(i32::from(bolt.x_q8) + i32::from(bolt.vx_q8));
        bolt.z_q8 = bolt.z_q8.saturating_add(bolt.vz_q8);
        bolt.lifetime = bolt.lifetime.saturating_sub(1);
        if bolt.lifetime == 0 || bolt.z_q8 > 18 * Q8_ONE as i16 {
            snapshot.entities.player_bolts[bolt_index] = Projectile::default();
            snapshot.combat.combo_multiplier = 1;
            snapshot.combat.combo_age = 0;
            missed_shot = true;
            continue;
        }
        if let Some(enemy_index) = snapshot.entities.enemies.iter().position(|enemy| {
            enemy.active
                && (i32::from(enemy.x_q8) - i32::from(bolt.x_q8)).abs() <= ENEMY_HIT_RADIUS_Q8
                && (i32::from(enemy.z_q8) - i32::from(bolt.z_q8)).abs() <= 150
        }) {
            hit_enemy(snapshot, enemy_index, events);
            snapshot.entities.player_bolts[bolt_index] = Projectile::default();
        }
    }
    missed_shot
}

fn hit_enemy(snapshot: &mut GameSnapshot, index: usize, events: &mut Vec<GameEvent>) {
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
        (EnemyKind::Leader, _) => 100,
        (_, true) => 20,
        (EnemyKind::Prism | EnemyKind::Needle, false) => 10,
        (EnemyKind::Bulwark, false) => 20,
    };
    snapshot.entities.enemies[index] = Enemy::default();
    award_kill(snapshot, points, events, GameEventKind::EnemyKilled);
}

pub(crate) fn advance_enemy_bolts(
    snapshot: &mut GameSnapshot,
    events: &mut Vec<GameEvent>,
) -> bool {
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
        if (i32::from(bolt.z_q8) - i32::from(INTERCEPTOR_Z_Q8)).abs() <= 70
            && (i32::from(bolt.x_q8) - i32::from(interceptor_x_q8(snapshot))).abs()
                <= PLAYER_HIT_RADIUS_Q8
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
    events: &mut Vec<GameEvent>,
) -> bool {
    let bolt = snapshot.entities.enemy_bolts[bolt_index];
    let dx = i32::from(bolt.x_q8) - i32::from(interceptor_x_q8(snapshot));
    let dz = i32::from(bolt.z_q8) - i32::from(INTERCEPTOR_Z_Q8);
    if dx * dx + dz * dz > MATCH_RADIUS_Q8 * MATCH_RADIUS_Q8 {
        return false;
    }
    if bolt.polarity == snapshot.player.polarity {
        snapshot.player.beam_charge = snapshot.player.beam_charge.saturating_add(12).min(100);
        events.push(event(snapshot, GameEventKind::MatchingAbsorption, 12));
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
    events: &mut Vec<GameEvent>,
) -> bool {
    let bolt = snapshot.entities.enemy_bolts[bolt_index];
    let column = ((i32::from(bolt.x_q8) + 7 * Q8_ONE) * SHIELD_COLUMNS as i32 / (14 * Q8_ONE))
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

pub(crate) fn fire_beam(snapshot: &mut GameSnapshot, events: &mut Vec<GameEvent>) {
    snapshot.player.beam_charge = 0;
    snapshot.player.beam_buffer = 0;
    events.push(event(snapshot, GameEventKind::BeamFired, 0));
    let x = i32::from(interceptor_x_q8(snapshot));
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
    let column = ((x + 7 * Q8_ONE) * SHIELD_COLUMNS as i32 / (14 * Q8_ONE))
        .clamp(0, SHIELD_COLUMNS as i32 - 1) as usize;
    for row in 0..SHIELD_ROWS {
        snapshot.entities.shield[row * SHIELD_COLUMNS + column] = 0;
    }
    if kills > 0 {
        let points = 12;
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
    events: &mut Vec<GameEvent>,
    kind: GameEventKind,
) {
    if snapshot.combat.combo_age > 0 && snapshot.combat.combo_age < COMBO_WINDOW_TICKS {
        snapshot.combat.combo_multiplier =
            snapshot.combat.combo_multiplier.saturating_add(1).min(5);
    } else {
        snapshot.combat.combo_multiplier = 1;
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

fn damage_interceptor(snapshot: &mut GameSnapshot, events: &mut Vec<GameEvent>) {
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
