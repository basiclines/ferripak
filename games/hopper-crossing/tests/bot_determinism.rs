use hopper_crossing::gameplay::{AttractDriver, GameMode, GameState};

#[test]
fn equal_snapshots_produce_equal_attract_intents() {
    let mut state = GameState::new();
    state.mode = GameMode::Attract;
    let snapshot = state.snapshot();
    let first = AttractDriver::new().intent(&snapshot);
    let second = AttractDriver::new().intent(&snapshot);

    assert_eq!(first, second);
}
