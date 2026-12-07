use tetrad_well::gameplay::{
    Coord, GameEvent, GameMode, Gameplay, Gravity, InputFrame,
    entities::Board,
    entities::{
        INPUT_HARD_DROP, INPUT_HOLD, INPUT_MOVE_NEG_U, INPUT_MOVE_POS_U, INPUT_ROTATE_GRAVITY,
        INPUT_START,
    },
    physics::{clear_complete_layers, complete_layers},
    rules::{gravity_interval, layer_score},
};

#[test]
fn hard_drop_locks_the_landing_shard_and_awards_distance_score() {
    let mut game = Gameplay::new();
    game.start_run(7);
    let result = game.tick_with_input(InputFrame {
        buttons: INPUT_HARD_DROP,
    });

    assert_eq!(result.mode, GameMode::Playing);
    assert_eq!(game.lock_count(), 1);
    assert_eq!(
        result
            .occupied
            .iter()
            .map(|word| word.count_ones())
            .sum::<u32>(),
        4
    );
    assert!(result.score > 0);
    assert!(result.ghost.is_some());
    assert_ne!(
        game.events() & (GameEvent::HardDrop.flag() | GameEvent::Locked.flag()),
        0
    );
}

#[test]
fn opposing_directions_cancel() {
    let mut game = Gameplay::new();
    game.start_run(13);
    let before = game.snapshot().active.unwrap().anchor;
    game.tick_with_input(InputFrame {
        buttons: INPUT_MOVE_POS_U | INPUT_MOVE_NEG_U,
    });
    assert_eq!(game.snapshot().active.unwrap().anchor.y, before.y);
}

#[test]
fn directional_repeat_moves_immediately_and_does_not_repeat_before_delay() {
    let mut game = Gameplay::new();
    game.start_run(11);
    let before = game.snapshot().active.unwrap().anchor;
    let held = InputFrame {
        buttons: INPUT_MOVE_POS_U,
    };

    game.tick_with_input(held);
    let after_one = game.snapshot().active.unwrap().anchor;
    game.tick_with_input(held);
    let after_two = game.snapshot().active.unwrap().anchor;

    assert_eq!(after_one.y, before.y + 1);
    assert_eq!(after_two.y, after_one.y);
}

#[test]
fn hold_is_limited_to_once_per_placement_and_gravity_rotation_is_explicit() {
    let mut game = Gameplay::new();
    game.start_run(19);
    let first = game.snapshot().active.unwrap().family;
    let hold = InputFrame {
        buttons: INPUT_HOLD,
    };
    game.tick_with_input(hold);
    let held = game.snapshot().held.unwrap().family;
    game.tick_with_input(hold);
    assert_eq!(game.snapshot().held.unwrap().family, held);
    assert_ne!(game.snapshot().active.unwrap().family, first);

    game.tick_with_input(InputFrame::default());
    game.tick_with_input(InputFrame {
        buttons: INPUT_ROTATE_GRAVITY,
    });
    assert_eq!(game.gravity(), Gravity::PositiveZ);
}

#[test]
fn pause_freezes_simulation_until_start_resumes() {
    let mut game = Gameplay::new();
    game.start_run(23);
    let paused = game.tick_with_input(InputFrame {
        buttons: INPUT_START,
    });
    assert_eq!(paused.mode, GameMode::Paused);
    let frame = paused.frame;
    assert_eq!(game.tick().frame, frame);

    game.tick_with_input(InputFrame::default());
    let resumed = game.tick_with_input(InputFrame {
        buttons: INPUT_START,
    });
    assert_eq!(resumed.mode, GameMode::Playing);
    assert_eq!(resumed.frame, frame);
}

#[test]
fn best_score_survives_new_runs() {
    let mut game = Gameplay::new();
    game.set_best_score(12_345);
    game.start_run(29);
    assert_eq!(game.snapshot().best_score, 12_345);
}

#[test]
fn full_gravity_plane_clears_and_scoring_scales_quadratically() {
    let mut board = Board::default();
    for y in 0..16 {
        for z in 0..8 {
            assert!(board.set(Coord::new(0, y, z), true));
        }
    }

    assert_eq!(complete_layers(&board, Gravity::PositiveX), vec![0]);
    assert_eq!(clear_complete_layers(&mut board, Gravity::PositiveX), 1);
    assert_eq!(board.occupied_count(), 0);
    assert_eq!(gravity_interval(0), 48);
    assert_eq!(gravity_interval(10), 8);
    assert_eq!(layer_score(2, 1), 800);
}
