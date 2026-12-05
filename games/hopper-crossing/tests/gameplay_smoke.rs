use hopper_crossing::gameplay::*;

#[test]
fn gameplay_modules_share_a_native_snapshot_boundary() {
    let mut state = GameState::new();
    let events = rules::step(
        &mut state,
        InputFrame {
            hop: Some(Direction::North),
            ..InputFrame::default()
        },
    );

    assert_eq!(events[0].kind, GameEventKind::Hop);
    assert_eq!(state.snapshot().courier.position, GridPosition::new(0, 1));
}
