use meteor_drift::gameplay::entities::{GravityCore, Meteor, MeteorSize, Shot};
use meteor_drift::gameplay::physics::{CORE_LIFETIME, Q16_ONE, WORLD_HALF_EXTENT};
use meteor_drift::gameplay::rules;
use meteor_drift::gameplay::save;
use meteor_drift::gameplay::{
    ArenaState, BotMode, BotState, CombatState, EntityPools, GameMode, GameState, InputFrame, Skiff,
};

fn populated_state() -> GameState {
    let mut state = GameState {
        tick: 1_234,
        rng_state: 0x1234_5678,
        next_entity_id: 9,
        mode: GameMode::Playing,
        lives: 2,
        score: 987,
        wave: 4,
        bot: BotState {
            mode: BotMode::QualityAssurance,
            decision_timer: 23,
        },
        combat: CombatState {
            combo: 3,
            combo_timer: 45,
            fire_cooldown: 6,
            burst_cooldown: 12,
            burst_charge: 80,
        },
        arena: ArenaState {
            wave_tick: 2_345,
            radius: 17 << 16,
            warned: true,
            ..ArenaState::default()
        },
        skiff: Skiff {
            x: -12_345,
            y: 5_678,
            vx: 321,
            vy: -654,
            heading: 42_000,
            immunity: 37,
            respawn: 37,
            buffered_fire: 3,
            buffered_burst: 4,
            held_buttons: 7,
            ..Skiff::default()
        },
        entities: EntityPools::default(),
        ..GameState::default()
    };
    state.entities.meteors[2] = Meteor {
        active: true,
        size: MeteorSize::Medium,
        has_core: true,
        id: 3,
        x: 10_000,
        y: -20_000,
        vx: -1_000,
        vy: 2_000,
        heading: 321,
        spin: -12,
        integrity: 1,
        age: 99,
        ..Meteor::default()
    };
    state.entities.shots[4] = Shot {
        active: true,
        bent: true,
        id: 6,
        x: 12,
        y: 34,
        vx: 56,
        vy: 78,
        age: 42,
    };
    state.entities.cores[1] = GravityCore {
        active: true,
        id: 8,
        x: -99,
        y: 101,
        age: 12,
        lifetime: 240,
        radius: 5 << 16,
        ..GravityCore::default()
    };
    state
}

#[test]
fn fixed_envelope_roundtrips_complete_simulation_state() {
    let state = populated_state();
    let encoded = save::encode(&state);
    assert_eq!(encoded.len(), save::SAVE_SIZE);
    assert_eq!(&encoded[..4], b"MDR3");
    assert_eq!(&encoded[38..40], &3u16.to_le_bytes());
    assert_eq!(&encoded[40..42], &45u16.to_le_bytes());
    assert_eq!(&encoded[48..52], &2_345u32.to_le_bytes());
    assert_eq!(&encoded[52..56], &(17i32 << 16).to_le_bytes());
    assert_eq!(save::decode(&encoded), Some(state));
}

#[test]
fn codec_roundtrips_every_mode_without_mutating_the_best_score_record() {
    for mode in [
        GameMode::Attract,
        GameMode::Playing,
        GameMode::Paused,
        GameMode::StageClear,
        GameMode::GameOver,
    ] {
        let mut state = populated_state();
        state.mode = mode;
        state.pause_return_mode = if mode == GameMode::Paused {
            GameMode::Playing
        } else {
            GameMode::Attract
        };
        assert_eq!(save::decode(&save::encode(&state)), Some(state));
    }
    let record = save::encode_high_score(123_456);
    assert_eq!(record.len(), save::HIGH_SCORE_SIZE);
    assert_eq!(save::decode_high_score(&record), Some(123_456));
    assert_eq!(save::decode_high_score(b"bad"), None);
}

#[test]
fn rejects_truncated_corrupt_invalid_and_duplicate_entity_records() {
    let encoded = save::encode(&populated_state());
    assert_eq!(save::decode(&encoded[..encoded.len() - 1]), None);
    let mut damaged = encoded;
    damaged[save::SAVE_SIZE - 1] = 1;
    assert_eq!(save::decode(&damaged), None);

    let mut bad_enum = save::encode(&populated_state());
    bad_enum[16 + 12] = 0xff;
    refresh_crc(&mut bad_enum);
    assert_eq!(save::decode(&bad_enum), None);

    let mut duplicate_id = save::encode(&populated_state());
    let first_meteor = 16 + 96 + 2 * 32;
    let second_meteor = first_meteor + 32;
    let source = duplicate_id[first_meteor..first_meteor + 32].to_vec();
    duplicate_id[second_meteor..second_meteor + 32].copy_from_slice(&source);
    refresh_crc(&mut duplicate_id);
    assert_eq!(save::decode(&duplicate_id), None);

    let mut bad_padding = save::encode(&populated_state());
    bad_padding[16 + 4_192] = 1;
    refresh_crc(&mut bad_padding);
    assert_eq!(save::decode(&bad_padding), None);
}

#[test]
fn crc_valid_save_with_extreme_skiff_coordinates_steps_without_overflow() {
    let mut encoded = save::encode(&populated_state());
    let skiff_x = 16 + 44;
    encoded[skiff_x..skiff_x + 4].copy_from_slice(&i32::MAX.to_le_bytes());
    encoded[skiff_x + 4..skiff_x + 8].copy_from_slice(&i32::MIN.to_le_bytes());
    refresh_crc(&mut encoded);

    let mut state = save::decode(&encoded).expect("extreme signed coordinates are valid");
    assert_eq!(state.skiff.x, i32::MAX);
    assert_eq!(state.skiff.y, i32::MIN);

    let snapshot = rules::step(&mut state, InputFrame::default());
    assert!((-WORLD_HALF_EXTENT..WORLD_HALF_EXTENT).contains(&snapshot.skiff.x));
    assert!((-WORLD_HALF_EXTENT..WORLD_HALF_EXTENT).contains(&snapshot.skiff.y));
}

#[test]
fn crc_valid_save_with_extreme_skiff_and_shot_velocities_steps_without_overflow() {
    let mut state = populated_state();
    state.skiff.vx = i32::MIN;
    state.skiff.vy = i32::MIN;
    state.entities.shots[4].vx = i32::MIN;
    state.entities.shots[4].vy = i32::MIN;
    let mut encoded = save::encode(&state);
    refresh_crc(&mut encoded);

    let mut decoded = save::decode(&encoded).expect("extreme signed velocities are valid");
    let snapshot = rules::step(&mut decoded, InputFrame::default());

    assert!((-WORLD_HALF_EXTENT..WORLD_HALF_EXTENT).contains(&snapshot.skiff.x));
    assert!((-WORLD_HALF_EXTENT..WORLD_HALF_EXTENT).contains(&snapshot.skiff.y));
}

#[test]
fn rejects_crc_valid_core_records_with_lifetime_mismatched_to_their_type() {
    const BURST_LIFETIME: u16 = 36;
    const BURST_RADIUS: i32 = 6 * Q16_ONE;
    let core_record = 16 + 96 + 80 * 32 + 32 * 24 + 24;
    let lifetime_offset = core_record + 18;

    let mut regular = save::encode(&populated_state());
    regular[lifetime_offset..lifetime_offset + 2]
        .copy_from_slice(&(CORE_LIFETIME - 1).to_le_bytes());
    refresh_crc(&mut regular);
    assert_eq!(save::decode(&regular), None);

    let mut burst_state = populated_state();
    burst_state.entities.cores[1].burst = true;
    burst_state.entities.cores[1].lifetime = BURST_LIFETIME;
    burst_state.entities.cores[1].radius = BURST_RADIUS;
    let mut burst = save::encode(&burst_state);
    burst[lifetime_offset..lifetime_offset + 2].copy_from_slice(&CORE_LIFETIME.to_le_bytes());
    refresh_crc(&mut burst);
    assert_eq!(save::decode(&burst), None);
}

fn refresh_crc(bytes: &mut [u8]) {
    let checksum = crc32(&bytes[16..]);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}
