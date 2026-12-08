use hopper_crossing::gameplay::{
    CameraMode, Direction, GameEventKind, GameMode, GameState, GridPosition, InputFrame, rules,
    stages,
};

fn hop(state: &mut GameState, direction: Direction) -> Vec<hopper_crossing::gameplay::GameEvent> {
    let mut events = Vec::new();
    for tick in 0..rules::HOP_TICKS {
        events.extend(rules::step(
            state,
            InputFrame {
                hop: (tick == 0).then_some(direction),
                ..InputFrame::default()
            },
        ));
    }
    events
}

#[test]
fn a_hop_takes_ten_ticks_and_scores_only_when_it_lands() {
    let mut state = GameState::new();
    for tick in 0..rules::HOP_TICKS - 1 {
        rules::step(
            &mut state,
            InputFrame {
                hop: (tick == 0).then_some(Direction::East),
                ..InputFrame::default()
            },
        );
    }
    assert_eq!(state.courier.position, GridPosition::new(5, 0));
    assert_eq!(state.score, 0);

    let events = rules::step(&mut state, InputFrame::default());
    assert_eq!(state.courier.position, GridPosition::new(6, 0));
    assert_eq!(state.score, 10);
    assert!(events.iter().any(|event| event.kind == GameEventKind::Hop));
}

#[test]
fn clean_hop_combos_pay_milestones_without_adding_idle_score() {
    let mut state = GameState::new();
    for _ in 0..5 {
        hop(&mut state, Direction::East);
    }
    let score_after_five = state.score;
    for _ in 0..3 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.run.combo, 5);
    assert_eq!(score_after_five, 100);
    assert_eq!(state.score, score_after_five);
}

#[test]
fn newest_buffered_direction_is_used_after_the_current_hop() {
    let mut state = GameState::new();
    rules::step(
        &mut state,
        InputFrame {
            hop: Some(Direction::East),
            ..InputFrame::default()
        },
    );
    for _ in 0..3 {
        rules::step(
            &mut state,
            InputFrame {
                hop: Some(Direction::West),
                ..InputFrame::default()
            },
        );
    }
    for _ in 0..rules::HOP_TICKS + 6 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.courier.position, GridPosition::new(5, 0));
}

#[test]
fn pause_freezes_the_simulation_tick_and_stage_timer() {
    let mut state = GameState::new();
    let timer = state.run.timer_ticks;
    rules::step(
        &mut state,
        InputFrame {
            pause: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Paused);
    assert_eq!(state.tick, 0);
    assert_eq!(state.run.timer_ticks, timer);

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

#[test]
fn camera_toggle_updates_snapshot_without_advancing_simulation() {
    let mut state = GameState::new();
    let tick = state.tick;
    let timer = state.run.timer_ticks;

    rules::step_with_camera_toggle(&mut state, InputFrame::default(), true);

    assert_eq!(state.camera_mode, CameraMode::DynamicChase);
    assert_eq!(
        state.snapshot().session.camera_mode,
        CameraMode::DynamicChase
    );
    assert_eq!(state.tick, tick + 1);
    assert_eq!(state.run.timer_ticks, timer - 1);

    state.mode = GameMode::Paused;
    rules::step_with_camera_toggle(&mut state, InputFrame::default(), true);
    assert_eq!(state.camera_mode, CameraMode::ArcadeOverhead);
    assert_eq!(state.tick, tick + 1);
    assert_eq!(state.run.timer_ticks, timer - 1);
}

#[test]
fn boundary_attempt_enters_lethal_grace_instead_of_wrapping() {
    let mut state = GameState::new();
    state.courier.position = GridPosition::new(0, 0);
    state.courier.current_q8 = (0, 0);
    state.courier.hop_from_q8 = (0, 0);
    rules::step(
        &mut state,
        InputFrame {
            hop: Some(Direction::West),
            ..InputFrame::default()
        },
    );
    assert_eq!(state.courier.position, GridPosition::new(0, 0));
    assert_eq!(state.courier.lethal_grace, rules::LETHAL_GRACE_TICKS);
}

#[test]
fn delivery_advances_target_and_third_delivery_clears_the_stage() {
    let mut state = GameState::new();
    state.run.deliveries = 2;
    let target_x = stages::dock_x(state.run.target);
    state.courier.position = GridPosition::new(target_x, 11);
    state.courier.current_q8 = (target_x * 256, 11 * 256);
    state.courier.hop_from_q8 = state.courier.current_q8;
    state.courier.lives = 2;
    state.courier.rewind_charges = 6;

    let events = hop(&mut state, Direction::North);
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::Delivery)
    );
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::StageClear)
    );
    assert_eq!(state.mode, GameMode::StageClear);
    assert_eq!(state.run.deliveries, 3);
    assert_eq!(state.courier.lives, 2);
    assert_eq!(state.courier.rewind_charges, 6);
    assert!(state.score >= 100);
    for _ in 0..60 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.mode, GameMode::Playing);
    assert_eq!(state.run.stage, 2);
    assert_eq!(state.run.wave, 2);
    assert_eq!(state.run.timer_ticks, 4_500);
}

#[test]
fn seeded_stage_delivers_to_each_dock_once() {
    let mut state = GameState::with_seed(0xAC25_568C, GameMode::Playing);
    let mut visited = [false; 3];

    for delivery in 0..3 {
        let target = state.run.target;
        assert!(
            !visited[target as usize],
            "dock {target} was selected twice"
        );
        visited[target as usize] = true;

        let x = stages::dock_x(target);
        state.courier.position = GridPosition::new(x, 11);
        state.courier.current_q8 = (x * 256, 11 * 256);
        state.courier.hop_from_q8 = state.courier.current_q8;
        let events = hop(&mut state, Direction::North);
        assert!(
            events
                .iter()
                .any(|event| event.kind == GameEventKind::Delivery)
        );
        assert_eq!(state.run.deliveries, delivery + 1);
    }

    assert_eq!(visited, [true; 3]);
    assert_eq!(state.mode, GameMode::StageClear);
}

#[test]
fn committed_last_life_enters_game_over_and_start_keeps_the_best_score() {
    let mut state = GameState::new();
    state.best_score = 500;
    state.courier.lives = 1;
    state.courier.position = GridPosition::new(0, 0);
    state.courier.current_q8 = (0, 0);
    rules::step(
        &mut state,
        InputFrame {
            hop: Some(Direction::West),
            ..InputFrame::default()
        },
    );
    for _ in 0..rules::LETHAL_GRACE_TICKS {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.mode, GameMode::GameOver);
    assert_eq!(state.courier.lives, 0);

    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Title);
    assert_eq!(state.score, 0);
    assert_eq!(state.best_score, 500);
}

#[test]
fn every_third_stage_starts_a_deterministic_ten_second_surge() {
    let mut state = GameState::new();
    state.run.stage = 3;
    state.run.wave = 3;
    state.run.timer_ticks = 601;

    let events = rules::step(&mut state, InputFrame::default());
    assert!(stages::surge_active(&state));
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::SurgeStart)
    );
    let x = stages::icebreaker_x_q8(&state);
    assert!(x < 0 || x > 11 * 256);
}

#[test]
fn title_and_attract_modes_are_deterministic_and_non_recording() {
    let mut state = GameState::new_title();
    for _ in 0..300 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.mode, GameMode::Attract);
    assert_eq!(state.score, 0);
    assert_eq!(state.courier.lives, 3);
    assert_eq!(state.run.timer_ticks, 4_500);
}
