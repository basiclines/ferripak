use hopper_crossing::gameplay::{GameEventKind, GameMode, GameState, InputFrame, rules};

#[test]
fn pause_freezes_the_simulation_tick_until_resumed() {
    let mut state = GameState::new();
    rules::step(
        &mut state,
        InputFrame {
            pause: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Paused);
    assert_eq!(state.tick, 0);

    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.tick, 0);

    let events = rules::step(
        &mut state,
        InputFrame {
            pause: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(events[0].kind, GameEventKind::Resumed);
    assert_eq!(state.mode, GameMode::Playing);
}
