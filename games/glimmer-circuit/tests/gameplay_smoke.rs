use glimmer_circuit::gameplay::*;

#[test]
fn native_gameplay_modules_share_a_stable_snapshot_boundary() {
    let mut state = GameState::new();
    assert_eq!(state.snapshot().mode, GameMode::Title);

    let started = rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(started[0].kind, GameEventKind::RunStarted);

    let ticked = rules::step(&mut state, InputFrame::default());
    assert_eq!(ticked[0].tick, 1);
    assert_eq!(state.snapshot().elapsed_ticks, 1);
}
