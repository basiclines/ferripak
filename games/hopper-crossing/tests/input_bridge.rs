use ferripak::button;
use hopper_crossing::{
    gameplay::Direction,
    input::{InputBridge, RetroPadState},
};

fn buttons(buttons: u16) -> RetroPadState {
    RetroPadState {
        buttons,
        ..RetroPadState::default()
    }
}

#[test]
fn dpad_and_shoulders_emit_only_fresh_direction_edges() {
    let mut bridge = InputBridge::default();
    assert_eq!(
        bridge.sample(buttons(button::UP)).frame.hop,
        Some(Direction::North)
    );
    assert_eq!(bridge.sample(buttons(button::UP)).frame.hop, None);
    bridge.sample(buttons(0));
    assert_eq!(
        bridge.sample(buttons(button::L)).frame.hop,
        Some(Direction::West)
    );
}

#[test]
fn contradictory_dpad_directions_do_not_create_a_hop() {
    let mut bridge = InputBridge::default();
    assert_eq!(
        bridge.sample(buttons(button::UP | button::DOWN)).frame.hop,
        None
    );
}

#[test]
fn stick_uses_deadzone_diagonal_tie_break_and_two_tick_rearm() {
    let mut bridge = InputBridge::default();
    assert_eq!(
        bridge
            .sample(RetroPadState {
                left_stick: (0.17, 0.0),
                ..RetroPadState::default()
            })
            .frame
            .hop,
        None
    );

    assert_eq!(
        bridge
            .sample(RetroPadState {
                left_stick: (0.6, 0.0),
                ..RetroPadState::default()
            })
            .frame
            .hop,
        None
    );

    let diagonal = RetroPadState {
        left_stick: (0.8, -0.8),
        ..RetroPadState::default()
    };
    assert_eq!(bridge.sample(diagonal).frame.hop, Some(Direction::North));
    assert_eq!(bridge.sample(diagonal).frame.hop, None);
    bridge.record_hop(Direction::East);
    bridge.sample(RetroPadState::default());
    bridge.sample(RetroPadState::default());
    assert_eq!(bridge.sample(diagonal).frame.hop, Some(Direction::East));
}

#[test]
fn pause_and_select_are_edges_while_brake_is_held_state() {
    let mut bridge = InputBridge::default();
    let start = bridge.sample(buttons(
        button::START | button::SELECT | button::B | button::X,
    ));
    assert!(start.frame.pause);
    assert!(start.select_pressed);
    assert!(start.camera_toggle_pressed);
    assert!(start.frame.brake);

    let held = bridge.sample(buttons(
        button::START | button::SELECT | button::B | button::X,
    ));
    assert!(!held.frame.pause);
    assert!(!held.select_pressed);
    assert!(!held.camera_toggle_pressed);
    assert!(held.frame.brake);
}

#[test]
fn confirm_button_starts_or_rewinds_only_on_a_fresh_press() {
    let mut bridge = InputBridge::default();
    let pressed = bridge.sample(buttons(button::A));
    assert!(pressed.frame.start);
    assert!(pressed.frame.rewind);

    let held = bridge.sample(buttons(button::A));
    assert!(!held.frame.start);
    assert!(!held.frame.rewind);
}

#[test]
fn diagonal_ties_default_vertical_until_a_hop_succeeds_on_an_axis() {
    let mut bridge = InputBridge::default();
    let diagonal = RetroPadState {
        left_stick: (0.8, -0.8),
        ..RetroPadState::default()
    };
    assert_eq!(bridge.sample(diagonal).frame.hop, Some(Direction::North));

    bridge.record_hop(Direction::West);
    bridge.sample(RetroPadState::default());
    bridge.sample(RetroPadState::default());
    assert_eq!(bridge.sample(diagonal).frame.hop, Some(Direction::East));
}
