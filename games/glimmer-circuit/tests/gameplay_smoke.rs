use glimmer_circuit::gameplay::*;

#[test]
fn native_gameplay_modules_share_a_stable_snapshot_boundary() {
    let mut state = GameState::new();
    assert_eq!(state.snapshot().run.mode, GameMode::Title);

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
    assert_eq!(state.snapshot().timing.elapsed_ticks, 1);
}

#[test]
fn gameplay_frame_preserves_events_for_the_effects_lane() {
    let mut gameplay = Gameplay::new();
    let frame = gameplay.tick(InputFrame {
        start: true,
        ..InputFrame::default()
    });

    assert_eq!(frame.snapshot.run.mode, GameMode::Playing);
    assert_eq!(frame.events.len(), 1);
    assert_eq!(frame.events[0].kind, GameEventKind::RunStarted);
}
