use hopper_crossing::gameplay::{
    CameraMode, Direction, GameState, InputFrame, rules,
    save::{
        PERSISTENT_SIZE, PersistentRecord, SAVE_SIZE, SaveError, SaveRecord, decode_state,
        load_state, save_state,
    },
    state::{CourierHistory, HistoryRecord, RunHistory, WorldHistory},
};

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0_u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}

fn refresh_crc(bytes: &mut [u8]) {
    let crc = crc32(&bytes[16..]);
    bytes[12..16].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn history_record_keeps_the_hcp3_wire_layout() {
    let mut state = GameState::new();
    state.rewind.history[0] = HistoryRecord {
        tick: 0x0102_0304,
        courier: CourierHistory {
            current_q8: (-2, 0x1234),
            hop_from_q8: (-300, 300),
            hop_to_q8: (1024, -1024),
            hop_elapsed: 7,
            player_flags: 5,
            pending: None,
            pending_age: 0,
            lethal_grace: 0,
            lives: 2,
        },
        run: RunHistory {
            target: 2,
            deliveries: 3,
            score: 0x1122_3344,
            timer_ticks: 0x5566,
            combo: 9,
            rng_state: 0x89ab_cdef,
        },
        world: WorldHistory {
            lane_phases: [
                0x1000, 0x1001, 0x1002, 0x1003, 0x1004, 0x1005, 0x1006, 0x1007, 0x1008, 0x1009,
            ],
            pickup_mask: 0xa1b2_c3d4,
            carrier_lane: -1,
            carrier_slot: 4,
            carrier_offset: 0x7788,
            held_input: 0x1234,
        },
    };
    state.rewind.history_head = 1;
    state.rewind.history_count = 1;

    let bytes = save_state(&state);
    let expected_record = [
        0x04, 0x03, 0x02, 0x01, 0xfe, 0xff, 0x34, 0x12, 0xd4, 0xfe, 0x2c, 0x01, 0x00, 0x04, 0x00,
        0xfc, 0x07, 0x05, 0x02, 0x03, 0x44, 0x33, 0x22, 0x11, 0x66, 0x55, 0x02, 0x09, 0x00, 0x10,
        0x01, 0x10, 0x02, 0x10, 0x03, 0x10, 0x04, 0x10, 0x05, 0x10, 0x06, 0x10, 0x07, 0x10, 0x08,
        0x10, 0x09, 0x10, 0xd4, 0xc3, 0xb2, 0xa1, 0xff, 0x04, 0x88, 0x77, 0xef, 0xcd, 0xab, 0x89,
        0x34, 0x12, 0x00, 0x00,
    ];
    assert_eq!(bytes.len(), SAVE_SIZE);
    assert_eq!(&bytes[144..208], expected_record);
    assert_eq!(save_state(&decode_state(&bytes).unwrap()), bytes);
}

#[test]
fn history_record_round_trips_buffered_input_and_lethal_grace() {
    let mut state = GameState::new();
    state.rewind.history[0].courier.pending = Some(Direction::West);
    state.rewind.history[0].courier.pending_age = 6;
    state.rewind.history[0].courier.lethal_grace = 4;
    state.rewind.history_head = 1;
    state.rewind.history_count = 1;

    let bytes = save_state(&state);
    let record = &bytes[144..208];
    assert_eq!(record[17], 0x20);
    assert_eq!(record[62], (-1_i8) as u8);
    assert_eq!(record[63], 6);

    let restored = decode_state(&bytes).unwrap();
    let courier = restored.rewind.history[0].courier;
    assert_eq!(courier.pending, Some(Direction::West));
    assert_eq!(courier.pending_age, 6);
    assert_eq!(courier.lethal_grace, 4);
    assert_eq!(save_state(&restored), bytes);
}

fn rewind_ready_state() -> GameState {
    let mut state = GameState::new();
    state.courier.rewind_charges = 6;
    for _ in 0..120 {
        rules::step(&mut state, InputFrame::default());
    }
    state
}

#[test]
fn history_captures_buffered_input_and_lethal_grace_before_the_tick() {
    let mut state = GameState::new();
    state.courier.pending = Some(Direction::West);
    state.courier.pending_age = 5;
    state.courier.lethal_grace = 4;

    rules::step(&mut state, InputFrame::default());

    let courier = state.rewind.history[0].courier;
    assert_eq!(courier.pending, Some(Direction::West));
    assert_eq!(courier.pending_age, 5);
    assert_eq!(courier.lethal_grace, 4);
}

#[test]
fn rewind_restores_buffered_input_and_its_age() {
    let mut state = rewind_ready_state();
    state.rewind.history[0].courier.pending = Some(Direction::North);
    state.rewind.history[0].courier.pending_age = 5;

    rules::step(
        &mut state,
        InputFrame {
            rewind: true,
            ..InputFrame::default()
        },
    );

    assert_eq!(state.courier.pending, Some(Direction::North));
    assert_eq!(state.courier.pending_age, 5);
}

#[test]
fn rewind_restores_lethal_grace() {
    let mut state = rewind_ready_state();
    state.rewind.history[0].courier.lethal_grace = 4;

    rules::step(
        &mut state,
        InputFrame {
            rewind: true,
            ..InputFrame::default()
        },
    );

    assert_eq!(state.courier.lethal_grace, 4);
}

#[test]
fn game_state_round_trips_fixed_width_history_and_future_simulation() {
    let mut control = GameState::new();
    control.best_score = 4_000;
    control.camera_mode = CameraMode::DynamicChase;
    control.courier.rewind_charges = 6;
    for tick in 0..75 {
        rules::step(
            &mut control,
            InputFrame {
                hop: (tick % 12 == 0).then_some(Direction::North),
                ..InputFrame::default()
            },
        );
    }
    let bytes = save_state(&control);
    assert_eq!(bytes.len(), SAVE_SIZE);
    assert_eq!(&bytes[..4], b"HCP3");
    assert_eq!(bytes[16] & 0x08, 0x08);
    let mut restored = GameState::new();
    restored.best_score = 4_000;
    load_state(&mut restored, &bytes).unwrap();
    assert_eq!(save_state(&restored), bytes);
    assert_eq!(restored.camera_mode, CameraMode::DynamicChase);

    for tick in 0..1_800 {
        let frame = InputFrame {
            hop: (tick % 17 == 0).then_some(match tick % 4 {
                0 => Direction::North,
                1 => Direction::East,
                2 => Direction::South,
                _ => Direction::West,
            }),
            ..InputFrame::default()
        };
        rules::step(&mut control, frame);
        rules::step(&mut restored, frame);
    }
    assert_eq!(save_state(&control), save_state(&restored));
    assert_eq!(restored.best_score, 4_000);
}

#[test]
fn rewind_restores_the_exact_120_tick_snapshot_and_spends_fuel_once() {
    let mut state = GameState::new();
    state.courier.rewind_charges = 6;
    for _ in 0..120 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.rewind.history_count, 120);
    assert_eq!(state.tick, 120);
    let events = rules::step(
        &mut state,
        InputFrame {
            rewind: true,
            ..InputFrame::default()
        },
    );
    assert!(
        events
            .iter()
            .any(|event| event.kind == hopper_crossing::gameplay::GameEventKind::Rewind)
    );
    assert_eq!(state.tick, 0);
    assert_eq!(state.run.timer_ticks, 4_500);
    assert_eq!(state.courier.rewind_charges, 3);
    assert_eq!(state.rewind.history_count, 0);
}

#[test]
fn rewind_is_unavailable_until_the_history_ring_is_full() {
    let mut state = GameState::new();
    state.courier.rewind_charges = 6;
    for _ in 0..119 {
        rules::step(&mut state, InputFrame::default());
    }
    let events = rules::step(
        &mut state,
        InputFrame {
            rewind: true,
            ..InputFrame::default()
        },
    );
    assert!(
        !events
            .iter()
            .any(|event| event.kind == hopper_crossing::gameplay::GameEventKind::Rewind)
    );
    assert_eq!(state.tick, 120);
    assert_eq!(state.courier.rewind_charges, 6);
    assert_eq!(state.rewind.history_count, 120);
}

#[test]
fn invalid_loads_are_rejected_without_mutating_the_live_state() {
    let valid = save_state(&GameState::new());
    let mut live = GameState::new();
    live.score = 987;

    let mut malformed = valid.to_vec();
    malformed[0] = b'X';
    assert_eq!(
        load_state(&mut live, &malformed),
        Err(SaveError::InvalidMagic)
    );
    assert_eq!(live.score, 987);

    let mut malformed = valid.to_vec();
    malformed[4] = 2;
    refresh_crc(&mut malformed);
    assert_eq!(decode_state(&malformed), Err(SaveError::UnsupportedVersion));

    let mut malformed = valid.to_vec();
    malformed[28] ^= 0x80;
    assert_eq!(decode_state(&malformed), Err(SaveError::InvalidChecksum));

    let mut malformed = valid.to_vec();
    malformed[16] = 99;
    refresh_crc(&mut malformed);
    assert_eq!(decode_state(&malformed), Err(SaveError::InvalidState));

    let mut malformed = valid.to_vec();
    malformed[16] |= 0x10;
    refresh_crc(&mut malformed);
    assert_eq!(decode_state(&malformed), Err(SaveError::InvalidState));

    let mut malformed = valid.to_vec();
    malformed[7_870] = 1;
    refresh_crc(&mut malformed);
    assert_eq!(
        decode_state(&malformed),
        Err(SaveError::NonzeroReservedBytes)
    );

    assert_eq!(
        decode_state(&valid[..SAVE_SIZE - 1]),
        Err(SaveError::InvalidLength)
    );
}

#[test]
fn save_ram_record_has_a_bounded_validated_encoding() {
    let record = PersistentRecord {
        best_score: 67_890,
        wave: 4,
    };
    let bytes = record.encode();
    assert_eq!(bytes.len(), PERSISTENT_SIZE);
    assert_eq!(PersistentRecord::decode(&bytes), Ok(record));

    let mut corrupted = bytes;
    corrupted[8] ^= 1;
    assert_eq!(
        PersistentRecord::decode(&corrupted),
        Err(SaveError::InvalidChecksum)
    );
}

#[test]
fn legacy_score_record_codec_remains_compatible() {
    let record = SaveRecord {
        score: 12_345,
        best_score: 67_890,
        wave: 4,
    };
    let bytes = record.encode();
    assert_eq!(bytes.len(), SAVE_SIZE);
    assert_eq!(SaveRecord::decode(&bytes), Ok(record));
}
