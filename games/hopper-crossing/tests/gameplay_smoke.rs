use hopper_crossing::gameplay::*;

#[test]
fn gameplay_modules_share_a_native_snapshot_boundary() {
    let mut state = GameState::new();
    let mut events = Vec::new();
    for tick in 0..rules::HOP_TICKS {
        events.extend(rules::step(
            &mut state,
            InputFrame {
                hop: (tick == 0).then_some(Direction::North),
                ..InputFrame::default()
            },
        ));
    }

    assert!(events.iter().any(|event| event.kind == GameEventKind::Hop));
    assert_eq!(state.snapshot().courier.position, GridPosition::new(5, 1));
}
