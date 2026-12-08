use glimmer_circuit::gameplay::{
    entities::{Direction, Position},
    input::{DpadInput, analog_direction, dpad_direction},
    rules::{self, GameEventKind, InputFrame},
    state::{GameMode, GameState},
};

fn start(state: &mut GameState) {
    rules::step(
        state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    state.held_mask = 0;
}

fn quiet_hunters(state: &mut GameState) {
    for (index, hunter) in state.hunters.iter_mut().enumerate() {
        hunter.position = Position::tile(19 - (index as i32 % 2) * 2, 17 - index as i32);
    }
}

#[test]
fn fixed_tick_motion_and_turn_buffer_stay_on_the_generated_board() {
    let mut state = GameState::new();
    start(&mut state);
    for _ in 0..20 {
        rules::step(
            &mut state,
            InputFrame {
                direction: Some(Direction::East),
                ..InputFrame::default()
            },
        );
    }
    assert_eq!(state.player_position, Position::tile(2, 1));
    assert_eq!(state.player_heading, Direction::East);

    state.player_position = Position::tile(21, 1);
    state.player_heading = Direction::East;
    state.buffered_direction = Some(Direction::East);
    for _ in 0..30 {
        rules::step(&mut state, InputFrame::default());
    }
    assert!(state.player_position.x < Position::tile(22, 1).x);
    assert_eq!(state.player_heading, Direction::East);
}

#[test]
fn held_turn_buffer_expires_and_wall_contact_still_allows_a_legal_turn() {
    let mut state = GameState::new();
    start(&mut state);
    state.player_position = Position::tile(21, 1);
    state.player_heading = Direction::East;

    for _ in 0..20 {
        rules::step(
            &mut state,
            InputFrame {
                direction: Some(Direction::North),
                ..InputFrame::default()
            },
        );
    }
    assert_eq!(state.player_heading, Direction::East);
    assert_eq!(state.buffered_direction, None);
    assert_eq!(state.player_position, Position::tile(21, 1));

    rules::step(&mut state, InputFrame::default());
    rules::step(
        &mut state,
        InputFrame {
            direction: Some(Direction::South),
            ..InputFrame::default()
        },
    );
    assert_eq!(state.player_heading, Direction::South);
    assert!(state.player_position.y > Position::tile(21, 1).y);
}

#[test]
fn pickups_combo_and_ribbon_costs_are_deterministic() {
    let mut state = GameState::new();
    start(&mut state);
    quiet_hunters(&mut state);
    state.player_position = state.lights[0].position;
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.score, 100);
    assert_eq!(state.collected_count(), 1);

    state.player_position = state.lights[1].position;
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.score, 300);
    assert_eq!(state.combo, 2);

    state.ribbon_charges = 2;
    state.held_mask = 0;
    let events = rules::step(
        &mut state,
        InputFrame {
            place_ribbon: true,
            long_ribbon: true,
            ..InputFrame::default()
        },
    );
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::RibbonPlaced)
    );
    assert_eq!(state.ribbon_charges, 0);
    assert_eq!(state.ribbon.unwrap().length, 4);
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.ribbon.unwrap().ticks_remaining, 148);
}

#[test]
fn ribbons_charge_and_open_a_gate_only_after_all_lights() {
    let mut state = GameState::new();
    start(&mut state);
    quiet_hunters(&mut state);
    state.collected_mask = (1 << 12) - 1;
    state.player_position = Position::tile(21, 19);
    state.gate.charge = 0;
    state.ribbon = Some(glimmer_circuit::gameplay::entities::Ribbon {
        origin: Position::tile(19, 19),
        heading: Direction::East,
        length: 2,
        ticks_remaining: 121,
        gate_id: 0,
    });

    for _ in 0..90 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.gate.charge, 3);
    let events = rules::step(
        &mut state,
        InputFrame {
            open_gate: true,
            ..InputFrame::default()
        },
    );
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::GateOpened)
    );
    assert!(state.gate.open);
    assert_eq!(state.mode, GameMode::Playing);
}

#[test]
fn hit_grace_pause_and_stage_progression_preserve_the_run() {
    let mut state = GameState::new();
    start(&mut state);
    state.player_position = Position::tile(5, 5);
    state.hunters[0].position = state.player_position;
    let events = rules::step(&mut state, InputFrame::default());
    assert!(events.iter().any(|event| event.kind == GameEventKind::Hit));
    assert_eq!(state.hearts, 2);
    let hearts = state.hearts;
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.hearts, hearts);

    state.held_mask = 0;
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Paused);
    state.held_mask = 0;
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Playing);

    quiet_hunters(&mut state);
    state.wave = 3;
    state.initialize_wave();
    state.mode = GameMode::Playing;
    state.collected_mask = (1 << 12) - 1;
    state.gate.charge = 3;
    state.gate_charges[0] = 3;
    state.player_position = state.gate_position;
    state.held_mask = 0;
    rules::step(
        &mut state,
        InputFrame {
            open_gate: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::StageClear);
    for _ in 0..180 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.stage, 2);
    assert_eq!(state.wave, 1);
    assert_eq!(state.mode, GameMode::Playing);
}

#[test]
fn final_heart_enters_game_over() {
    let mut state = GameState::new();
    start(&mut state);
    state.hearts = 1;
    state.player_position = Position::tile(5, 5);
    state.hunters[0].position = state.player_position;
    let events = rules::step(&mut state, InputFrame::default());
    assert_eq!(state.hearts, 0);
    assert_eq!(state.mode, GameMode::GameOver);
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::GameOver)
    );
}

#[test]
fn dpad_conflicts_are_rejected_and_analog_diagonal_ties_are_vertical() {
    assert_eq!(dpad_direction((1 << 4) | (1 << 5)), DpadInput::Conflicting);
    assert_eq!(
        dpad_direction((1 << 4) | (1 << 7)),
        DpadInput::Direction(Direction::North)
    );
    assert_eq!(analog_direction(0.7, -0.7), Some(Direction::North));
    assert_eq!(analog_direction(-0.2, 0.8), Some(Direction::South));
}
