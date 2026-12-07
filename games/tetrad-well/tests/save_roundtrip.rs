use tetrad_well::gameplay::{
    Gameplay, InputFrame,
    entities::INPUT_SELECT,
    entities::{INPUT_HARD_DROP, INPUT_MOVE_POS_V, INPUT_ROTATE_SHARD},
    save::{
        ENCODED_LEN, HEADER_LEN, HIGH_SCORE_LEN, MAGIC, PAYLOAD_LEN, STATE_CAPACITY, SaveError,
        VERSION, decode_high_score, encode_high_score,
    },
};

#[test]
fn title_and_paused_states_round_trip() {
    let title = Gameplay::new();
    let mut restored_title = Gameplay::new();
    restored_title.load_state(&title.save_state()).unwrap();
    assert_eq!(restored_title.save_state(), title.save_state());

    let mut paused = Gameplay::new();
    paused.start_run(5);
    paused.tick_with_input(InputFrame {
        buttons: tetrad_well::gameplay::entities::INPUT_START,
    });
    let mut restored_paused = Gameplay::new();
    restored_paused.load_state(&paused.save_state()).unwrap();
    assert_eq!(restored_paused.save_state(), paused.save_state());
}

#[test]
fn game_over_state_round_trips_without_an_active_shard() {
    let mut game = Gameplay::new();
    game.start_run(31);
    for _ in 0..64 {
        game.tick_with_input(InputFrame {
            buttons: INPUT_HARD_DROP,
        });
        game.tick_with_input(InputFrame::default());
        if game.mode() == tetrad_well::gameplay::GameMode::GameOver {
            break;
        }
    }
    assert_eq!(game.mode(), tetrad_well::gameplay::GameMode::GameOver);

    let mut restored = Gameplay::new();
    restored.load_state(&game.save_state()).unwrap();
    assert_eq!(restored.save_state(), game.save_state());
}

#[test]
fn persistent_high_score_record_round_trips_and_checks_integrity() {
    let encoded = encode_high_score(0x1234_5678_9abc_def0);
    assert_eq!(encoded.len(), HIGH_SCORE_LEN);
    assert_eq!(decode_high_score(&encoded).unwrap(), 0x1234_5678_9abc_def0);
    let mut corrupt = encoded;
    corrupt[4] ^= 1;
    assert_eq!(decode_high_score(&corrupt), Err(SaveError::InvalidChecksum));
}

#[test]
fn gameplay_state_round_trips_and_replays_identical_inputs() {
    let mut original = Gameplay::new();
    original.start_run(0x1234_5678);
    original.tick_with_input(InputFrame {
        buttons: INPUT_MOVE_POS_V,
    });
    original.tick_with_input(InputFrame::default());
    original.tick_with_input(InputFrame {
        buttons: INPUT_ROTATE_SHARD,
    });
    original.tick_with_input(InputFrame::default());
    original.tick_with_input(InputFrame {
        buttons: INPUT_HARD_DROP,
    });

    let encoded = original.save_state();
    assert_eq!(encoded.len(), ENCODED_LEN);
    assert!(STATE_CAPACITY >= encoded.len());
    assert_eq!(&encoded[..4], &MAGIC);
    assert_eq!(u16::from_le_bytes([encoded[4], encoded[5]]), VERSION);
    assert_eq!(
        u16::from_le_bytes([encoded[6], encoded[7]]) as usize,
        HEADER_LEN
    );
    assert_eq!(
        u32::from_le_bytes(encoded[8..12].try_into().unwrap()) as usize,
        PAYLOAD_LEN
    );

    let expected = original.snapshot();
    let mut restored = Gameplay::new();
    restored.load_state(&encoded).unwrap();
    assert_eq!(restored.snapshot(), expected);
    assert_eq!(restored.save_state(), encoded);

    for buttons in [
        INPUT_MOVE_POS_V,
        0,
        INPUT_HARD_DROP,
        0,
        INPUT_ROTATE_SHARD,
        0,
        INPUT_SELECT,
        0,
    ] {
        let input = InputFrame { buttons };
        assert_eq!(
            original.tick_with_input(input),
            restored.tick_with_input(input)
        );
    }
}

#[test]
fn invalid_saves_are_rejected_without_mutating_live_state() {
    let mut game = Gameplay::new();
    game.start_run(99);
    let before = game.snapshot();
    let mut bad_crc = game.save_state();
    bad_crc[HEADER_LEN + 64] ^= 0x80;

    assert_eq!(game.load_state(&bad_crc), Err(SaveError::InvalidChecksum));
    assert_eq!(game.snapshot(), before);
    assert_eq!(game.load_state(&[0; 8]), Err(SaveError::InvalidLength));
}

#[test]
fn unknown_versions_and_reserved_bits_are_rejected() {
    let mut game = Gameplay::new();
    game.start_run(101);
    let bytes = game.save_state();
    let mut unknown_version = bytes.clone();
    unknown_version[4] = 2;
    assert_eq!(
        game.load_state(&unknown_version),
        Err(SaveError::UnsupportedVersion)
    );

    let mut bad_flags = bytes;
    bad_flags[HEADER_LEN + 3] |= 0x80;
    let checksum = crc32(&bad_flags[HEADER_LEN..]);
    bad_flags[12..16].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(game.load_state(&bad_flags), Err(SaveError::InvalidState));
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
