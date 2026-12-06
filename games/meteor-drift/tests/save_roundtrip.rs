use meteor_drift::gameplay::{GameMode, GameState, save};

#[test]
fn save_roundtrip_preserves_scaffold_state_and_rejects_bad_checksum() {
    let mut state = GameState::default();
    state.tick = 1_234;
    state.mode = GameMode::Playing;
    state.score = 987;
    state.skiff.x = -12_345;
    state.skiff.heading = 42_000;

    let encoded = save::encode(&state);
    assert_eq!(encoded.len(), save::SAVE_SIZE);
    assert_eq!(save::decode(&encoded), Some(state));

    let mut damaged = encoded;
    damaged[save::SAVE_SIZE - 1] = 1;
    assert_eq!(save::decode(&damaged), None);
}
