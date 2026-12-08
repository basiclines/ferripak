use glimmer_circuit::gameplay::{
    entities::{Direction, Position, Ribbon},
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
    state.input.held_mask = 0;
}

fn quiet_hunters(state: &mut GameState) {
    for (index, hunter) in state.enemies.hunters.iter_mut().enumerate() {
        hunter.position = Position::tile(19 - (index as i32 % 2) * 2, 17 - index as i32);
    }
}

fn warden_state() -> GameState {
    let mut state = GameState::new();
    start(&mut state);
    state.run.stage = 3;
    state.run.wave = 3;
    state.initialize_wave();
    quiet_hunters(&mut state);
    state.player.position = Position::tile(5, 5);
    state.enemies.hunters[3].position = state.player.position;
    state.enemies.warden_plates = 3;
    state.enemies.warden_phase = 1;
    state.enemies.warden_phase_timer = 45;
    state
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
    assert_eq!(state.player.position, Position::tile(2, 1));
    assert_eq!(state.player.heading, Direction::East);

    state.player.position = Position::tile(21, 1);
    state.player.heading = Direction::East;
    state.input.buffered_direction = Some(Direction::East);
    for _ in 0..30 {
        rules::step(&mut state, InputFrame::default());
    }
    assert!(state.player.position.x < Position::tile(22, 1).x);
    assert_eq!(state.player.heading, Direction::East);
}

#[test]
fn held_turn_buffer_expires_and_wall_contact_still_allows_a_legal_turn() {
    let mut state = GameState::new();
    start(&mut state);
    state.player.position = Position::tile(21, 1);
    state.player.heading = Direction::East;

    for _ in 0..20 {
        rules::step(
            &mut state,
            InputFrame {
                direction: Some(Direction::North),
                ..InputFrame::default()
            },
        );
    }
    assert_eq!(state.player.heading, Direction::East);
    assert_eq!(state.input.buffered_direction, None);
    assert_eq!(state.player.position, Position::tile(21, 1));

    rules::step(&mut state, InputFrame::default());
    rules::step(
        &mut state,
        InputFrame {
            direction: Some(Direction::South),
            ..InputFrame::default()
        },
    );
    assert_eq!(state.player.heading, Direction::South);
    assert!(state.player.position.y > Position::tile(21, 1).y);
}

#[test]
fn pickups_combo_and_ribbon_costs_are_deterministic() {
    let mut state = GameState::new();
    start(&mut state);
    quiet_hunters(&mut state);
    state.player.position = state.objectives.lights[0].position;
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.run.score, 100);
    assert_eq!(state.collected_count(), 1);

    state.player.position = state.objectives.lights[1].position;
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.run.score, 300);
    assert_eq!(state.objectives.combo, 2);

    state.objectives.ribbon_charges = 2;
    state.input.held_mask = 0;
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
    assert_eq!(state.objectives.ribbon_charges, 0);
    assert_eq!(state.objectives.ribbon.unwrap().length, 4);
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.objectives.ribbon.unwrap().ticks_remaining, 148);
}

#[test]
fn ribbons_charge_and_open_a_gate_only_after_all_lights() {
    let mut state = GameState::new();
    start(&mut state);
    quiet_hunters(&mut state);
    state.objectives.collected_mask = (1 << 12) - 1;
    state.player.position = Position::tile(21, 19);
    state.objectives.gate.charge = 0;
    state.objectives.ribbon = Some(glimmer_circuit::gameplay::entities::Ribbon {
        origin: Position::tile(19, 19),
        heading: Direction::East,
        length: 2,
        ticks_remaining: 121,
        gate_id: 0,
    });

    for _ in 0..90 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.objectives.gate.charge, 3);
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
    assert!(state.objectives.gate.open);
    assert_eq!(state.run.mode, GameMode::Playing);
}

#[test]
fn hit_grace_pause_and_stage_progression_preserve_the_run() {
    let mut state = GameState::new();
    start(&mut state);
    state.player.position = Position::tile(5, 5);
    state.enemies.hunters[0].position = state.player.position;
    let events = rules::step(&mut state, InputFrame::default());
    assert!(events.iter().any(|event| event.kind == GameEventKind::Hit));
    assert_eq!(state.player.hearts, 2);
    let hearts = state.player.hearts;
    rules::step(&mut state, InputFrame::default());
    assert_eq!(state.player.hearts, hearts);

    state.input.held_mask = 0;
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.run.mode, GameMode::Paused);
    state.input.held_mask = 0;
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.run.mode, GameMode::Playing);

    quiet_hunters(&mut state);
    state.run.wave = 3;
    state.initialize_wave();
    state.run.mode = GameMode::Playing;
    state.objectives.collected_mask = (1 << 12) - 1;
    state.objectives.gate.charge = 3;
    state.objectives.gate_charges[0] = 3;
    state.player.position = state.objectives.gate_position;
    state.input.held_mask = 0;
    rules::step(
        &mut state,
        InputFrame {
            open_gate: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.run.mode, GameMode::StageClear);
    for _ in 0..180 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.run.stage, 2);
    assert_eq!(state.run.wave, 1);
    assert_eq!(state.run.mode, GameMode::Playing);
}

#[test]
fn final_heart_enters_game_over() {
    let mut state = GameState::new();
    start(&mut state);
    state.player.hearts = 1;
    state.player.position = Position::tile(5, 5);
    state.enemies.hunters[0].position = state.player.position;
    let events = rules::step(&mut state, InputFrame::default());
    assert_eq!(state.player.hearts, 0);
    assert_eq!(state.run.mode, GameMode::GameOver);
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

#[test]
fn warden_requires_a_nearby_live_ribbon_and_recoils_harmlessly() {
    let mut state = warden_state();
    state.objectives.ribbon = Some(Ribbon {
        origin: state.player.position,
        heading: Direction::East,
        length: 4,
        ticks_remaining: 100,
        gate_id: 0,
    });
    let far = rules::step(&mut state, InputFrame::default());
    assert!(far.iter().any(|event| event.kind == GameEventKind::Hit));
    assert_eq!(state.enemies.warden_plates, 3);

    let mut state = warden_state();
    state.objectives.ribbon = Some(Ribbon {
        origin: Position::tile(3, 5),
        heading: Direction::East,
        length: 2,
        ticks_remaining: 100,
        gate_id: 0,
    });
    let tagged = rules::step(&mut state, InputFrame::default());
    assert!(
        tagged
            .iter()
            .any(|event| event.kind == GameEventKind::WardenPlateDisabled)
    );
    assert_eq!(state.enemies.warden_plates, 2);
    assert_eq!(state.enemies.hunters[3].decision_timer, 0x80 | 30);

    let recoiling = rules::step(&mut state, InputFrame::default());
    assert!(
        !recoiling
            .iter()
            .any(|event| event.kind == GameEventKind::Hit)
    );
    assert_eq!(state.enemies.hunters[3].decision_timer, 0x80 | 29);
    for _ in 0..29 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.enemies.hunters[3].decision_timer, 0);
    assert_eq!(state.enemies.warden_plates, 2);
}

#[test]
fn warden_near_miss_cooldown_does_not_make_its_body_harmless() {
    let mut state = warden_state();
    state.enemies.warden_phase = 0;
    state.enemies.warden_phase_timer = 0;
    state.enemies.hunters[3].position =
        Position::new(state.player.position.x + 3_300, state.player.position.y);

    let near_miss = rules::step(&mut state, InputFrame::default());
    assert!(
        near_miss
            .iter()
            .any(|event| event.kind == GameEventKind::NearMiss)
    );
    assert_eq!(state.enemies.hunters[3].decision_timer, 90);
    assert_eq!(state.player.hearts, 3);
    state.enemies.hunters[3].position = state.player.position;
    let contact = rules::step(&mut state, InputFrame::default());
    assert!(contact.iter().any(|event| event.kind == GameEventKind::Hit));
    assert_eq!(state.player.hearts, 2);
}
