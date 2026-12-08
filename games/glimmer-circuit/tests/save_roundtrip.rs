use glimmer_circuit::gameplay::{
    Gameplay,
    entities::Direction,
    rules::InputFrame,
    save::{
        PersistentRecord, SAVE_SIZE, SaveError, decode_payload, decode_record, decode_state,
        encode_payload, encode_record, encode_state, load_state,
    },
    state::GameState,
};

#[test]
fn fixed_save_envelope_round_trips_payload_and_rejects_corruption() {
    let mut payload = [0; 128];
    payload[0..4].copy_from_slice(&0x474c_4301_u32.to_le_bytes());
    payload[32..36].copy_from_slice(&1_800_u32.to_le_bytes());

    let encoded = encode_payload(&payload);
    assert_eq!(encoded.len(), SAVE_SIZE);
    assert_eq!(&encoded[..4], b"GLC1");
    assert_eq!(decode_payload(&encoded), Ok(payload));

    let mut corrupted = encoded;
    corrupted[24] ^= 0x80;
    assert_eq!(decode_payload(&corrupted), Err(SaveError::InvalidChecksum));
}

#[test]
fn game_state_round_trips_and_replays_identical_future_ticks() {
    let mut original = Gameplay::new();
    original.tick(InputFrame {
        start: true,
        ..InputFrame::default()
    });
    for tick in 0..240 {
        original.tick(InputFrame {
            direction: Some(direction_for(tick)),
            ..InputFrame::default()
        });
    }

    let encoded = original.save_state();
    assert_eq!(encoded.len(), 144);
    assert_eq!(&encoded[..4], b"GLC1");
    let decoded = decode_state(&encoded).unwrap();
    assert_eq!(encode_state(&decoded), encoded);

    let mut restored = Gameplay::new();
    restored.load_state(&encoded).unwrap();
    for tick in 0..1_800 {
        let input = InputFrame {
            direction: Some(direction_for(tick)),
            ..InputFrame::default()
        };
        original.tick(input);
        restored.tick(input);
    }
    assert_eq!(original.save_state(), restored.save_state());
}

#[test]
fn attract_gate_open_state_round_trips_before_and_after_the_next_tick() {
    let mut game = Gameplay::new();
    game.start_attract();
    let state = game.state_mut();
    state.objectives.collected_mask = (1 << 12) - 1;
    state.objectives.gate.charge = 3;
    state.objectives.gate_charges[0] = 3;
    state.player.position = state.objectives.gate_position;

    let opened = game.tick(InputFrame {
        open_gate: true,
        ..InputFrame::default()
    });
    assert!(
        opened
            .events
            .iter()
            .any(|event| event.kind == glimmer_circuit::gameplay::rules::GameEventKind::GateOpened)
    );
    assert_eq!(game.state().timing.mode_timer, 256);
    assert!(game.state().objectives.gate.open);
    assert_attract_save_round_trips(&game);

    game.tick(InputFrame {
        direction: Some(Direction::East),
        ..InputFrame::default()
    });
    assert_eq!(game.state().timing.mode_timer, 256);
    assert!(game.state().objectives.gate.open);
    assert_attract_save_round_trips(&game);
}

#[test]
fn invalid_state_is_rejected_without_mutating_the_live_game() {
    let mut live = GameState::new();
    let before = live.clone();
    let mut bytes = encode_state(&live);
    bytes[16 + 122] = 1;
    rewrite_checksum(&mut bytes);

    assert_eq!(
        load_state(&mut live, &bytes),
        Err(SaveError::InvalidReserved)
    );
    assert_eq!(live, before);
}

#[test]
fn warden_recoil_timer_round_trips_and_rejects_out_of_range_values() {
    let mut state = GameState::new();
    state.run.stage = 3;
    state.run.wave = 3;
    state.run.furthest_stage = 3;
    state.initialize_wave();
    state.enemies.hunters[3].decision_timer = 0x80 | 19;
    let bytes = encode_state(&state);
    assert_eq!(decode_state(&bytes).unwrap(), state);

    let mut invalid = bytes;
    invalid[16 + 52 + 3 * 10 + 9] = 0x80 | 31;
    rewrite_checksum(&mut invalid);
    assert_eq!(decode_state(&invalid), Err(SaveError::InvalidState));
}

#[test]
fn persistent_score_record_is_versioned_and_checksummed() {
    let record = PersistentRecord {
        best_score: 12_345,
        furthest_stage: 7,
    };
    let bytes = encode_record(record);
    assert_eq!(decode_record(&bytes), Ok(record));

    let mut corrupt = bytes;
    corrupt[20] ^= 1;
    assert_eq!(decode_record(&corrupt), Err(SaveError::InvalidChecksum));
}

fn direction_for(tick: u32) -> Direction {
    match (tick / 60) % 4 {
        0 => Direction::East,
        1 => Direction::South,
        2 => Direction::West,
        _ => Direction::North,
    }
}

fn assert_attract_save_round_trips(game: &Gameplay) {
    let bytes = game.save_state();
    let mut restored = Gameplay::new();
    restored.load_state(&bytes).unwrap();
    assert_eq!(restored.save_state(), bytes);
    assert!(restored.state().objectives.gate.open);
}

fn rewrite_checksum(bytes: &mut [u8]) {
    let mut crc = !0_u32;
    for byte in &bytes[16..] {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0_u32.wrapping_sub(crc & 1)));
        }
    }
    bytes[12..16].copy_from_slice(&(!crc).to_le_bytes());
}
