use hopper_crossing::{
    fx_audio::{
        camera::{self, CameraMode},
        synth,
    },
    gameplay::{Direction, GameEvent, GameEventKind, GameState},
};

#[test]
fn event_and_snapshot_consumers_remain_read_only() {
    let state = GameState::new();
    let snapshot = state.snapshot();
    let event = GameEvent {
        kind: GameEventKind::Hop,
        tick: 1,
    };

    assert_eq!(synth::cues(&[event])[0].frequency_hz, 180);
    assert_eq!(
        camera::frame(CameraMode::DynamicChase, &snapshot).focus,
        snapshot.courier.position
    );
    assert_ne!(Direction::North.delta(), Direction::South.delta());
    assert_eq!(state.snapshot(), snapshot);
}
