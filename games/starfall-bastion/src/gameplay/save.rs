use crate::gameplay::entities::{
    Enemy, EnemyKind, MAX_ENEMY_HIT_POINTS, MAX_ENEMY_LANE_INDEX, MAX_ENEMY_LATERAL_VELOCITY_Q8,
    MAX_ENEMY_ROW_INDEX, MAX_PROJECTILE_DEPTH_VELOCITY_Q8, MAX_PROJECTILE_LATERAL_VELOCITY_Q8,
    Projectile,
};
use crate::gameplay::input::MAX_PHASE_BUFFER_TICKS;
use crate::gameplay::physics::{
    ARENA_Z_MAX_Q8, ARENA_Z_MIN_Q8, PLAYER_MAX_SPEED_Q16, RAIL_LIMIT_Q8_I16, RAIL_LIMIT_Q16,
};
use crate::gameplay::rules::{
    BEAM_TRAVEL_TICKS, FIRE_INTERVAL_TICKS, INPUT_BUFFER_TICKS, INVULNERABILITY_TICKS,
    LEADER_STAGE_CLEAR_TICKS, PHASE_COOLDOWN_TICKS,
};
use crate::gameplay::rules::{decoded_flags, encoded_flags};
use crate::gameplay::stages::{FIRST_STAGE, FIRST_WAVE, LEADER_WAVE, MAX_DIVE_TIMER_TICKS};
use crate::gameplay::state::{
    BASE_COMBO_MULTIPLIER, COMBO_WINDOW_TICKS, CombatState, ENEMY_BOLT_CAPACITY, ENEMY_CAPACITY,
    EntityState, FormationState, GameSnapshot, GameState, MAX_BEAM_CHARGE, MAX_COMBO_MULTIPLIER,
    MAX_LIVES, MAX_SHIELD_INTEGRITY, PLAYER_BOLT_CAPACITY, PlayerState, Polarity, ProgressionState,
    SHIELD_CELLS,
};

pub const SAVE_STATE_SIZE: usize = 936;
pub const HIGH_SCORE_SIZE: usize = 16;
const LEGACY_SAVE_FORMAT_VERSION: u16 = 1;
const SAVE_FORMAT_VERSION: u16 = 2;
const HIGH_SCORE_FORMAT_VERSION: u16 = 1;
const MAGIC: &[u8; 4] = b"SFB3";
const HIGH_SCORE_MAGIC: &[u8; 4] = b"SFBH";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidHeader,
    InvalidChecksum,
    InvalidPayload,
}

pub fn encode(snapshot: &GameSnapshot) -> [u8; SAVE_STATE_SIZE] {
    let mut bytes = [0; SAVE_STATE_SIZE];
    bytes[..4].copy_from_slice(MAGIC);
    bytes[4..6].copy_from_slice(&SAVE_FORMAT_VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(SAVE_STATE_SIZE as u16).to_le_bytes());
    bytes[12..16].copy_from_slice(&snapshot.tick.to_le_bytes());

    bytes[16] = snapshot.state.to_byte();
    bytes[17] = snapshot.paused_from.to_byte();
    bytes[18] = encoded_flags(snapshot);
    bytes[19] = snapshot.player.polarity.to_byte();
    bytes[20] = snapshot.progression.stage;
    bytes[21] = snapshot.progression.wave;
    bytes[22] = snapshot.progression.lives;
    bytes[23] = snapshot.combat.combo_multiplier;
    bytes[24] = snapshot.player.invulnerability;
    bytes[25] = snapshot.player.phase_cooldown;
    bytes[26] = snapshot.player.beam_charge;
    bytes[27] = snapshot.player.fire_cooldown;
    bytes[28] = snapshot.player.launch_buffer;
    bytes[29] = snapshot.player.beam_buffer;
    bytes[30..34].copy_from_slice(&snapshot.progression.score.to_le_bytes());
    bytes[34..38].copy_from_slice(&snapshot.progression.best_score.to_le_bytes());
    bytes[38..42].copy_from_slice(&snapshot.player.interceptor_x_q16.to_le_bytes());
    bytes[42..46].copy_from_slice(&snapshot.player.interceptor_velocity_q16.to_le_bytes());
    bytes[46] = snapshot.combat.combo_age;
    bytes[47..49].copy_from_slice(&snapshot.progression.state_timer.to_le_bytes());
    bytes[49..53].copy_from_slice(&snapshot.formation.rng.to_le_bytes());
    pack_shield(&snapshot.entities.shield, &mut bytes[53..62]);
    encode_enemies(&snapshot.entities.enemies, &mut bytes[64..736]);
    encode_projectiles(&snapshot.entities.enemy_bolts, &mut bytes[736..880]);
    encode_projectiles(&snapshot.entities.player_bolts, &mut bytes[880..916]);
    bytes[916] = snapshot.player.beam_ticks_remaining;
    bytes[917..919].copy_from_slice(&snapshot.player.beam_x_q8.to_le_bytes());
    let checksum = crc32(&bytes[16..]);
    bytes[8..12].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn decode(bytes: &[u8]) -> Result<GameSnapshot, SaveError> {
    let version = validate_header(bytes)?;
    let expected = read_u32(bytes, 8);
    if crc32(&bytes[16..]) != expected {
        return Err(SaveError::InvalidChecksum);
    }

    let (formation_left_to_right, leader_clear, recording, phase_buffer) = decoded_flags(bytes[18]);
    let mut snapshot = GameSnapshot {
        state: GameState::from_byte(bytes[16]).ok_or(SaveError::InvalidPayload)?,
        paused_from: GameState::from_byte(bytes[17]).ok_or(SaveError::InvalidPayload)?,
        tick: read_u32(bytes, 12),
        progression: ProgressionState {
            stage: bytes[20],
            wave: bytes[21],
            lives: bytes[22],
            score: read_u32(bytes, 30),
            best_score: read_u32(bytes, 34),
            state_timer: u16::from_le_bytes([bytes[47], bytes[48]]),
            leader_clear,
        },
        player: PlayerState {
            invulnerability: bytes[24],
            phase_cooldown: bytes[25],
            beam_charge: bytes[26],
            beam_ticks_remaining: if version >= SAVE_FORMAT_VERSION {
                bytes[916]
            } else {
                0
            },
            beam_x_q8: if version >= SAVE_FORMAT_VERSION {
                read_i16(bytes, 917)
            } else {
                0
            },
            fire_cooldown: bytes[27],
            launch_buffer: bytes[28],
            beam_buffer: bytes[29],
            interceptor_x_q16: read_i32(bytes, 38),
            interceptor_velocity_q16: read_i32(bytes, 42),
            polarity: Polarity::from_byte(bytes[19]).ok_or(SaveError::InvalidPayload)?,
            phase_buffer,
        },
        combat: CombatState {
            combo_multiplier: bytes[23],
            combo_age: bytes[46],
        },
        formation: FormationState {
            rng: read_u32(bytes, 49),
            formation_left_to_right,
        },
        entities: EntityState::default(),
        recording,
    };
    unpack_shield(&bytes[53..62], &mut snapshot.entities.shield)?;
    decode_enemies(&bytes[64..736], &mut snapshot.entities.enemies)?;
    decode_projectiles(&bytes[736..880], &mut snapshot.entities.enemy_bolts)?;
    decode_projectiles(&bytes[880..916], &mut snapshot.entities.player_bolts)?;
    validate_snapshot(&snapshot, bytes, version)?;
    Ok(snapshot)
}

pub fn encode_best_score(score: u32) -> [u8; HIGH_SCORE_SIZE] {
    let mut bytes = [0; HIGH_SCORE_SIZE];
    bytes[..4].copy_from_slice(HIGH_SCORE_MAGIC);
    bytes[4..6].copy_from_slice(&HIGH_SCORE_FORMAT_VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(HIGH_SCORE_SIZE as u16).to_le_bytes());
    bytes[8..12].copy_from_slice(&score.to_le_bytes());
    let checksum = crc32(&bytes[4..12]);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn decode_best_score(bytes: &[u8]) -> Result<u32, SaveError> {
    if bytes.len() != HIGH_SCORE_SIZE {
        return Err(SaveError::InvalidLength);
    }
    if bytes.iter().all(|byte| *byte == 0) {
        return Ok(0);
    }
    if &bytes[..4] != HIGH_SCORE_MAGIC
        || u16::from_le_bytes([bytes[4], bytes[5]]) != HIGH_SCORE_FORMAT_VERSION
        || u16::from_le_bytes([bytes[6], bytes[7]]) as usize != HIGH_SCORE_SIZE
    {
        return Err(SaveError::InvalidHeader);
    }
    if crc32(&bytes[4..12]) != read_u32(bytes, 12) {
        return Err(SaveError::InvalidChecksum);
    }
    Ok(read_u32(bytes, 8))
}

fn validate_header(bytes: &[u8]) -> Result<u16, SaveError> {
    if bytes.len() != SAVE_STATE_SIZE {
        return Err(SaveError::InvalidLength);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if &bytes[..4] != MAGIC
        || !matches!(version, LEGACY_SAVE_FORMAT_VERSION | SAVE_FORMAT_VERSION)
        || u16::from_le_bytes([bytes[6], bytes[7]]) as usize != SAVE_STATE_SIZE
    {
        return Err(SaveError::InvalidHeader);
    }
    Ok(version)
}

fn validate_snapshot(snapshot: &GameSnapshot, bytes: &[u8], version: u16) -> Result<(), SaveError> {
    let reserved_start = if version == LEGACY_SAVE_FORMAT_VERSION {
        916
    } else {
        919
    };
    let paused_state_valid = snapshot.state != GameState::Paused
        || matches!(
            snapshot.paused_from,
            GameState::Playing | GameState::StageClear
        );
    let phase_flags_valid = snapshot.player.phase_buffer <= MAX_PHASE_BUFFER_TICKS;
    if !paused_state_valid
        || !phase_flags_valid
        || bytes[62..64].iter().any(|byte| *byte != 0)
        || bytes[reserved_start..].iter().any(|byte| *byte != 0)
        || snapshot.progression.stage < FIRST_STAGE
        || !(FIRST_WAVE..=LEADER_WAVE).contains(&snapshot.progression.wave)
        || snapshot.progression.lives > MAX_LIVES
        || !(BASE_COMBO_MULTIPLIER..=MAX_COMBO_MULTIPLIER)
            .contains(&snapshot.combat.combo_multiplier)
        || snapshot.combat.combo_age > COMBO_WINDOW_TICKS
        || snapshot.player.invulnerability > INVULNERABILITY_TICKS
        || snapshot.player.phase_cooldown > PHASE_COOLDOWN_TICKS
        || snapshot.player.beam_charge > MAX_BEAM_CHARGE
        || snapshot.player.beam_ticks_remaining > BEAM_TRAVEL_TICKS
        || !(-RAIL_LIMIT_Q8_I16..=RAIL_LIMIT_Q8_I16).contains(&snapshot.player.beam_x_q8)
        || (snapshot.player.beam_ticks_remaining == 0 && snapshot.player.beam_x_q8 != 0)
        || snapshot.player.fire_cooldown > FIRE_INTERVAL_TICKS
        || snapshot.player.launch_buffer > INPUT_BUFFER_TICKS
        || snapshot.player.beam_buffer > INPUT_BUFFER_TICKS
        || snapshot.progression.state_timer > LEADER_STAGE_CLEAR_TICKS
        || snapshot.formation.rng == 0
        || !(-RAIL_LIMIT_Q16..=RAIL_LIMIT_Q16).contains(&snapshot.player.interceptor_x_q16)
        || !(-PLAYER_MAX_SPEED_Q16..=PLAYER_MAX_SPEED_Q16)
            .contains(&snapshot.player.interceptor_velocity_q16)
        || snapshot
            .entities
            .shield
            .iter()
            .any(|integrity| *integrity > MAX_SHIELD_INTEGRITY)
    {
        return Err(SaveError::InvalidPayload);
    }
    for enemy in &snapshot.entities.enemies {
        validate_enemy(enemy)?;
    }
    for bolt in &snapshot.entities.enemy_bolts {
        validate_projectile(bolt)?;
        if bolt.active && bolt.vz_q8 >= 0 {
            return Err(SaveError::InvalidPayload);
        }
    }
    for bolt in &snapshot.entities.player_bolts {
        validate_projectile(bolt)?;
        if bolt.active && bolt.vz_q8 <= 0 {
            return Err(SaveError::InvalidPayload);
        }
    }
    if snapshot
        .entities
        .enemy_bolts
        .iter()
        .filter(|bolt| bolt.active)
        .count()
        > ENEMY_BOLT_CAPACITY
        || snapshot
            .entities
            .player_bolts
            .iter()
            .filter(|bolt| bolt.active)
            .count()
            > PLAYER_BOLT_CAPACITY
    {
        return Err(SaveError::InvalidPayload);
    }
    Ok(())
}

fn validate_enemy(enemy: &Enemy) -> Result<(), SaveError> {
    if !enemy.active {
        return if *enemy == Enemy::default() {
            Ok(())
        } else {
            Err(SaveError::InvalidPayload)
        };
    }
    if enemy.lane > MAX_ENEMY_LANE_INDEX
        || enemy.row > MAX_ENEMY_ROW_INDEX
        || enemy.hit_points == 0
        || enemy.hit_points > MAX_ENEMY_HIT_POINTS
        || !(-RAIL_LIMIT_Q8_I16..=RAIL_LIMIT_Q8_I16).contains(&enemy.x_q8)
        || !(ARENA_Z_MIN_Q8..=ARENA_Z_MAX_Q8).contains(&enemy.z_q8)
        || !(-MAX_ENEMY_LATERAL_VELOCITY_Q8..=MAX_ENEMY_LATERAL_VELOCITY_Q8).contains(&enemy.vx_q8)
        || enemy.action_timer > MAX_DIVE_TIMER_TICKS
        || (enemy.diving && enemy.action_timer == 0)
    {
        return Err(SaveError::InvalidPayload);
    }
    Ok(())
}

fn validate_projectile(bolt: &Projectile) -> Result<(), SaveError> {
    if !bolt.active {
        return if *bolt == Projectile::default() {
            Ok(())
        } else {
            Err(SaveError::InvalidPayload)
        };
    }
    if bolt.lifetime == 0
        || !(-RAIL_LIMIT_Q8_I16..=RAIL_LIMIT_Q8_I16).contains(&bolt.x_q8)
        || !(ARENA_Z_MIN_Q8..=ARENA_Z_MAX_Q8).contains(&bolt.z_q8)
        || !(-MAX_PROJECTILE_LATERAL_VELOCITY_Q8..=MAX_PROJECTILE_LATERAL_VELOCITY_Q8)
            .contains(&bolt.vx_q8)
        || !(-MAX_PROJECTILE_DEPTH_VELOCITY_Q8..=MAX_PROJECTILE_DEPTH_VELOCITY_Q8)
            .contains(&bolt.vz_q8)
        || bolt.vz_q8 == 0
    {
        return Err(SaveError::InvalidPayload);
    }
    Ok(())
}

fn encode_enemies(enemies: &[Enemy; ENEMY_CAPACITY], bytes: &mut [u8]) {
    for (enemy, record) in enemies.iter().zip(bytes.chunks_exact_mut(12)) {
        record[0] = u8::from(enemy.active) | (u8::from(enemy.diving) << 1);
        record[1] = (enemy.kind.to_byte() << 4) | (enemy.hit_points & 0x0f);
        record[2] = enemy.lane;
        record[3] = enemy.row;
        record[4..6].copy_from_slice(&enemy.x_q8.to_le_bytes());
        record[6..8].copy_from_slice(&enemy.z_q8.to_le_bytes());
        record[8..10].copy_from_slice(&enemy.vx_q8.to_le_bytes());
        record[10..12].copy_from_slice(&enemy.action_timer.to_le_bytes());
    }
}

fn decode_enemies(bytes: &[u8], enemies: &mut [Enemy; ENEMY_CAPACITY]) -> Result<(), SaveError> {
    for (enemy, record) in enemies.iter_mut().zip(bytes.chunks_exact(12)) {
        if record[0] & !3 != 0 || record[1] & 0x0c != 0 {
            return Err(SaveError::InvalidPayload);
        }
        let kind = EnemyKind::from_byte(record[1] >> 4).ok_or(SaveError::InvalidPayload)?;
        *enemy = Enemy {
            active: record[0] & 1 != 0,
            diving: record[0] & 2 != 0,
            kind,
            hit_points: record[1] & 0x0f,
            lane: record[2],
            row: record[3],
            x_q8: read_i16(record, 4),
            z_q8: read_i16(record, 6),
            vx_q8: read_i16(record, 8),
            action_timer: u16::from_le_bytes([record[10], record[11]]),
        };
    }
    Ok(())
}

fn encode_projectiles(projectiles: &[Projectile], bytes: &mut [u8]) {
    for (bolt, record) in projectiles.iter().zip(bytes.chunks_exact_mut(12)) {
        record[0] = u8::from(bolt.active) | (u8::from(bolt.polarity == Polarity::Void) << 1);
        record[2..4].copy_from_slice(&bolt.x_q8.to_le_bytes());
        record[4..6].copy_from_slice(&bolt.z_q8.to_le_bytes());
        record[6..8].copy_from_slice(&bolt.vx_q8.to_le_bytes());
        record[8..10].copy_from_slice(&bolt.vz_q8.to_le_bytes());
        record[10..12].copy_from_slice(&bolt.lifetime.to_le_bytes());
    }
}

fn decode_projectiles(bytes: &[u8], bolts: &mut [Projectile]) -> Result<(), SaveError> {
    for (bolt, record) in bolts.iter_mut().zip(bytes.chunks_exact(12)) {
        if record[0] & !3 != 0 || record[1] != 0 {
            return Err(SaveError::InvalidPayload);
        }
        *bolt = Projectile {
            active: record[0] & 1 != 0,
            polarity: if record[0] & 2 == 0 {
                Polarity::Solar
            } else {
                Polarity::Void
            },
            x_q8: read_i16(record, 2),
            z_q8: read_i16(record, 4),
            vx_q8: read_i16(record, 6),
            vz_q8: read_i16(record, 8),
            lifetime: u16::from_le_bytes([record[10], record[11]]),
        };
    }
    Ok(())
}

fn pack_shield(shield: &[u8; SHIELD_CELLS], bytes: &mut [u8]) {
    for (index, integrity) in shield.iter().copied().enumerate() {
        bytes[index / 4] |= (integrity & 3) << ((index % 4) * 2);
    }
}

fn unpack_shield(bytes: &[u8], shield: &mut [u8; SHIELD_CELLS]) -> Result<(), SaveError> {
    if bytes[8] & 0b1100_0000 != 0 {
        return Err(SaveError::InvalidPayload);
    }
    for (index, integrity) in shield.iter_mut().enumerate() {
        *integrity = (bytes[index / 4] >> ((index % 4) * 2)) & 3;
    }
    Ok(())
}

fn read_i16(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_i32(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("fixed field width"),
    )
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("fixed field width"),
    )
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}
