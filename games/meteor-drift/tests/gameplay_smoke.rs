use meteor_drift::gameplay::*;

#[test]
fn step_exposes_a_render_neutral_snapshot_and_event() {
    let mut state = GameState::default();
    let snapshot = rules::step(
        &mut state,
        InputFrame {
            fire: true,
            turn: 1,
            ..InputFrame::default()
        },
    );

    assert_eq!(snapshot.tick, 1);
    assert_eq!(snapshot.skiff.heading, 1);
    assert_eq!(snapshot.events, [GameEvent::PulseFired]);
    assert_eq!(stages::opening_meteors(3), 8);
    assert!(stages::is_corefront(4));
}
