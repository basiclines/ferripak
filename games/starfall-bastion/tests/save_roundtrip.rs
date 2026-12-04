use starfall_bastion::gameplay::entities::{EnemyKind, Projectile};
use starfall_bastion::gameplay::physics::{ARENA_Z_MAX_Q8, ARENA_Z_MIN_Q8, Q8_ONE};
use starfall_bastion::gameplay::rules::{BEAM_TRAVEL_TICKS, GameEvent, advance};
use starfall_bastion::gameplay::save::{
    HIGH_SCORE_SIZE, SAVE_STATE_SIZE, SaveError, decode, decode_best_score, encode,
    encode_best_score,
};
use starfall_bastion::gameplay::stages::{DIVE_TRAVEL_TICKS, DIVE_WARNING_TICKS};
use starfall_bastion::gameplay::{GameSnapshot, Polarity, bot::QaBot};

fn rich_snapshot() -> GameSnapshot {
    let mut snapshot = GameSnapshot::new_run(300);
    snapshot.tick = 42;
    snapshot.progression.score = 120;
    snapshot.progression.lives = 2;
    snapshot.player.polarity = Polarity::Void;
    snapshot.player.beam_charge = 48;
    snapshot.player.beam_ticks_remaining = 7;
    snapshot.player.beam_x_q8 = 3 * Q8_ONE as i16;
    snapshot.player.invulnerability = 70;
    snapshot.player.launch_buffer = 4;
    snapshot.player.beam_buffer = 2;
    snapshot.player.phase_buffer = 15;
    snapshot.entities.enemies[0].diving = true;
    snapshot.entities.enemies[0].action_timer = 17;
    snapshot.entities.enemies[0].vx_q8 = 12;
    snapshot.entities.enemy_bolts[0] = Projectile {
        active: true,
        polarity: Polarity::Void,
        x_q8: 3 * 256,
        z_q8: 4 * 256,
        vx_q8: -4,
        vz_q8: -33,
        lifetime: 12,
    };
    snapshot.entities.player_bolts[0] = Projectile {
        active: true,
        polarity: Polarity::Void,
        x_q8: -2 * 256,
        z_q8: -3 * 256,
        vx_q8: 0,
        vz_q8: 108,
        lifetime: 40,
    };
    snapshot.entities.shield[5] = 0;
    snapshot
}

fn refresh_crc(bytes: &mut [u8]) {
    let mut crc = !0u32;
    for byte in &bytes[16..] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    bytes[8..12].copy_from_slice(&(!crc).to_le_bytes());
}

fn bot_run(
    mut snapshot: GameSnapshot,
    mut bot: QaBot,
    ticks: usize,
) -> (GameSnapshot, Vec<GameEvent>) {
    let mut trace = Vec::new();
    for _ in 0..ticks {
        let input = bot.next_input(&snapshot);
        trace.extend(advance(&mut snapshot, input));
    }
    (snapshot, trace)
}

#[test]
fn fixed_936_byte_payload_roundtrips_all_deterministic_fields() {
    let snapshot = rich_snapshot();
    let bytes = encode(&snapshot);
    assert_eq!(bytes.len(), SAVE_STATE_SIZE);
    assert_eq!(&bytes[..4], b"SFB3");
    assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]) as usize, 936);
    let restored = decode(&bytes).unwrap();
    assert_eq!(restored, snapshot);
    assert_eq!(encode(&restored), bytes);
    assert_eq!(restored.entities.enemies[0].kind, EnemyKind::Prism);
}

#[test]
fn save_rejects_bad_checksum_header_and_invalid_payload() {
    let bytes = encode(&rich_snapshot());
    let mut corrupted = bytes;
    corrupted[30] ^= 1;
    assert_eq!(decode(&corrupted), Err(SaveError::InvalidChecksum));

    let mut wrong_version = bytes;
    wrong_version[4] = 3;
    assert_eq!(decode(&wrong_version), Err(SaveError::InvalidHeader));

    let mut invalid_lives = bytes;
    invalid_lives[22] = 4;
    refresh_crc(&mut invalid_lives);
    assert_eq!(decode(&invalid_lives), Err(SaveError::InvalidPayload));

    let mut invalid_reserved = bytes;
    invalid_reserved[919] = 1;
    refresh_crc(&mut invalid_reserved);
    assert_eq!(decode(&invalid_reserved), Err(SaveError::InvalidPayload));

    let mut invalid_signed_boundary = bytes;
    invalid_signed_boundary[38..42].copy_from_slice(&i32::MIN.to_le_bytes());
    refresh_crc(&mut invalid_signed_boundary);
    assert_eq!(
        decode(&invalid_signed_boundary),
        Err(SaveError::InvalidPayload)
    );

    let mut invalid_beam_timer = bytes;
    invalid_beam_timer[916] = BEAM_TRAVEL_TICKS + 1;
    refresh_crc(&mut invalid_beam_timer);
    assert_eq!(decode(&invalid_beam_timer), Err(SaveError::InvalidPayload));
}

#[test]
fn legacy_save_decodes_with_no_beam_in_flight() {
    let snapshot = GameSnapshot::new_run(0);
    let mut bytes = encode(&snapshot);
    bytes[4..6].copy_from_slice(&1u16.to_le_bytes());
    refresh_crc(&mut bytes);

    assert_eq!(decode(&bytes), Ok(snapshot));
}

#[test]
fn save_roundtrip_remains_valid_during_a_top_row_dive() {
    let mut snapshot = GameSnapshot::new_run(0);
    snapshot.entities.enemies[0].diving = true;
    snapshot.entities.enemies[0].action_timer = DIVE_WARNING_TICKS + DIVE_TRAVEL_TICKS;
    snapshot.entities.enemies[0].z_q8 = 10 * Q8_ONE as i16;

    for _ in 0..75 {
        advance(&mut snapshot, Default::default());
        let z_q8 = snapshot.entities.enemies[0].z_q8;
        assert!((ARENA_Z_MIN_Q8..=ARENA_Z_MAX_Q8).contains(&z_q8));
    }

    assert_eq!(snapshot.entities.enemies[0].z_q8, ARENA_Z_MIN_Q8);
    assert_eq!(decode(&encode(&snapshot)), Ok(snapshot));
}

#[test]
fn restored_simulation_matches_the_same_next_1800_ticks_and_events() {
    let mut snapshot = GameSnapshot::new_run(0);
    let mut bot = QaBot::default();
    (0..240).for_each(|_| {
        let input = bot.next_input(&snapshot);
        advance(&mut snapshot, input);
    });
    let restored = decode(&encode(&snapshot)).unwrap();
    let left = bot_run(snapshot, bot, 1_800);
    let right = bot_run(restored, bot, 1_800);
    assert_eq!(left, right);
}

#[test]
fn persistent_best_score_record_is_fixed_size_and_validated() {
    assert_eq!(decode_best_score(&[0; HIGH_SCORE_SIZE]), Ok(0));
    let encoded = encode_best_score(98_765);
    assert_eq!(encoded.len(), HIGH_SCORE_SIZE);
    assert_eq!(decode_best_score(&encoded), Ok(98_765));

    let mut damaged = encoded;
    damaged[8] ^= 1;
    assert_eq!(decode_best_score(&damaged), Err(SaveError::InvalidChecksum));
    assert_eq!(
        decode_best_score(&encoded[..HIGH_SCORE_SIZE - 1]),
        Err(SaveError::InvalidLength)
    );
}
