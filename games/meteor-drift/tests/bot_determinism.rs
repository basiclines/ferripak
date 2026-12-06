use meteor_drift::gameplay::bot::{input_for_state, input_for_tick};
use meteor_drift::gameplay::entities::{Meteor, MeteorSize};
use meteor_drift::gameplay::physics::Q16_ONE;
use meteor_drift::gameplay::rules;
use meteor_drift::gameplay::{BotMode, GameEvent, GameMode, GameState, InputFrame};

fn qa_run() -> (GameState, Vec<GameEvent>) {
    let mut state = GameState::default();
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    state.bot.mode = BotMode::QualityAssurance;
    let mut events = Vec::new();
    for _ in 0..1_800 {
        events.extend(rules::step(&mut state, InputFrame::default()).events);
    }
    (state, events)
}

#[test]
fn seeded_input_is_repeatable_and_has_active_action_windows() {
    let first: Vec<_> = (0..1_800)
        .map(|tick| input_for_tick(0x4d44_5233, tick))
        .collect();
    let second: Vec<_> = (0..1_800)
        .map(|tick| input_for_tick(0x4d44_5233, tick))
        .collect();
    assert_eq!(first, second);
    assert!(first.iter().any(|input| input.thrust));
    assert!(first.iter().any(|input| input.brake));
    assert!(first.iter().any(|input| input.fire));
    assert!(first.iter().any(|input| input.gravity_burst));
}

#[test]
fn state_driven_qa_bot_replays_1800_ticks_with_gameplay_progress() {
    let mut probe = GameState::default();
    rules::step(
        &mut probe,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    probe.bot.mode = BotMode::QualityAssurance;
    assert_eq!(input_for_state(&probe), input_for_state(&probe));

    let first = qa_run();
    let replay = qa_run();
    assert_eq!(first, replay);
    assert!(first.0.tick >= 1_800);
    assert!(first.0.score > 0);
    assert!(first.1.contains(&GameEvent::MeteorHit));
    assert!(first.1.contains(&GameEvent::BoundaryWarning));
}

#[test]
fn qa_bot_keeps_scoring_without_game_over_through_1800_ticks() {
    let mut state = GameState::default();
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    state.bot.mode = BotMode::QualityAssurance;

    let mut score_at_900 = 0;
    for frame in 1..=1_800 {
        rules::step(&mut state, InputFrame::default());
        if frame == 900 {
            score_at_900 = state.score;
        }
    }

    assert!(
        score_at_900 > 0,
        "attract bot had no score at frame 900 (mode {:?}, lives {})",
        state.mode,
        state.lives
    );
    assert_ne!(
        state.mode,
        GameMode::GameOver,
        "attract bot reached game-over by frame 1800"
    );
    assert!(
        state.score > score_at_900,
        "attract bot did not continue scoring after frame 900"
    );
}

#[test]
fn attract_mode_enters_its_deterministic_demo_after_the_title() {
    let mut state = GameState::default();
    for _ in 0..121 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.mode, GameMode::Playing);
    assert_eq!(state.bot.mode, BotMode::Attract);
    for _ in 0..240 {
        rules::step(&mut state, InputFrame::default());
    }
    assert!(state.score > 0);
}

#[test]
fn bot_aims_at_the_nearest_target_across_the_wrapped_seam() {
    let mut state = GameState {
        mode: GameMode::Playing,
        ..GameState::default()
    };
    state.skiff.x = 23 * Q16_ONE;
    state.entities.meteors[0] = Meteor {
        active: true,
        size: MeteorSize::Small,
        id: 1,
        x: -23 * Q16_ONE,
        ..Meteor::default()
    };
    state.entities.meteors[1] = Meteor {
        active: true,
        size: MeteorSize::Small,
        id: 2,
        x: 17 * Q16_ONE,
        ..Meteor::default()
    };

    assert_eq!(input_for_state(&state).turn, 0);
}

#[test]
fn burst_edge_uses_effective_bot_and_player_inputs() {
    let mut bot_state = GameState {
        mode: GameMode::Playing,
        ..GameState::default()
    };
    bot_state.bot.mode = BotMode::QualityAssurance;
    bot_state.combat.burst_charge = 100;
    let bot_snapshot = rules::step(&mut bot_state, InputFrame::default());
    assert!(bot_snapshot.events.contains(&GameEvent::GravityBurst));

    let mut player_state = GameState {
        mode: GameMode::Playing,
        ..GameState::default()
    };
    player_state.bot.mode = BotMode::QualityAssurance;
    player_state.combat.burst_charge = 100;
    let player_snapshot = rules::step(
        &mut player_state,
        InputFrame {
            gravity_burst: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(player_state.bot.mode, BotMode::Off);
    assert!(player_snapshot.events.contains(&GameEvent::GravityBurst));
}
