use starfall_bastion::gameplay::bot::{ATTRACT_LOOP_TICKS, AttractDemo};
use starfall_bastion::gameplay::entities::{Enemy, EnemyKind, Projectile};
use starfall_bastion::gameplay::rules::{GameEventKind, InputFrame, advance};
use starfall_bastion::gameplay::{GameSnapshot, GameState, Polarity};

#[test]
fn attract_demo_is_deterministic_active_and_loops_after_thirty_seconds() {
    let mut first = AttractDemo::new();
    let mut second = AttractDemo::new();
    let mut shots = 0;
    let mut kills = 0;
    let mut wave_transitions = 0;

    for _ in 0..ATTRACT_LOOP_TICKS {
        let events = first.advance();
        second.advance();
        assert_eq!(first, second);
        assert_ne!(first.snapshot().state, GameState::GameOver);
        assert!(!first.snapshot().recording);
        assert_eq!(first.snapshot().progression.score, 0);
        assert_eq!(first.snapshot().progression.best_score, 0);
        assert_eq!(first.presentation_snapshot().state, GameState::Title);
        shots += events
            .iter()
            .filter(|event| event.kind == GameEventKind::ShotFired)
            .count();
        kills += events
            .iter()
            .filter(|event| event.kind == GameEventKind::EnemyKilled)
            .count();
        wave_transitions += events
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    GameEventKind::WaveCleared | GameEventKind::StageCleared
                )
            })
            .count();
    }

    assert!(shots > 0);
    assert!(kills > 0);
    assert!(wave_transitions > 0);
    assert_eq!(first.elapsed_ticks(), 0);
    assert_eq!(first.snapshot().tick, 0);
}

#[test]
fn attract_state_isolated_from_live_title_and_resets_cleanly() {
    let mut live_title = GameSnapshot::default();
    live_title.progression.score = 45;
    live_title.progression.best_score = 900;
    let unchanged_title = live_title;
    let mut demo = AttractDemo::new();

    for _ in 0..120 {
        demo.advance();
    }

    assert_eq!(live_title, unchanged_title);
    assert_eq!(demo.snapshot().state, GameState::Playing);
    assert_eq!(demo.snapshot().progression.score, 0);
    assert_eq!(demo.snapshot().progression.best_score, 0);
    demo.reset();
    assert_eq!(demo, AttractDemo::new());
}

#[test]
fn start_and_confirm_enter_recordable_play_without_reusing_attract_state() {
    for input in [
        InputFrame {
            confirm: true,
            ..InputFrame::default()
        },
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    ] {
        let mut title = GameSnapshot::default();
        let mut demo = AttractDemo::new();
        for _ in 0..20 {
            demo.advance();
        }
        let attract_before_start = demo;

        advance(&mut title, input);

        assert_eq!(title.state, GameState::Playing);
        assert!(title.recording);
        assert_eq!(demo, attract_before_start);
    }
}

#[test]
fn nonrecording_rules_preserve_score_and_best_on_kills_and_wave_clear() {
    let mut killed = GameSnapshot::new_run(90);
    killed.recording = false;
    killed.progression.score = 25;
    killed.entities.enemies[0] = Enemy {
        active: true,
        kind: EnemyKind::Prism,
        hit_points: 1,
        x_q8: 0,
        z_q8: 0,
        ..Enemy::default()
    };
    killed.entities.player_bolts[0] = Projectile {
        active: true,
        x_q8: 0,
        z_q8: -108,
        vz_q8: 108,
        lifetime: 20,
        ..Projectile::default()
    };

    advance(&mut killed, InputFrame::default());

    assert_eq!(killed.progression.score, 25);
    assert_eq!(killed.progression.best_score, 90);

    let mut cleared = GameSnapshot::new_run(90);
    cleared.recording = false;
    cleared.progression.score = 25;
    cleared.entities.enemies = [Enemy::default(); 56];

    advance(&mut cleared, InputFrame::default());

    assert_eq!(cleared.state, GameState::StageClear);
    assert_eq!(cleared.progression.score, 25);
    assert_eq!(cleared.progression.best_score, 90);

    let mut game_over = GameSnapshot::new_run(90);
    game_over.recording = false;
    game_over.progression.score = 25;
    game_over.progression.lives = 1;
    game_over.entities.shield = [0; 35];
    game_over.entities.enemy_bolts[0] = Projectile {
        active: true,
        polarity: Polarity::Void,
        x_q8: 0,
        z_q8: -7 * 256 + 20,
        vz_q8: -33,
        lifetime: 20,
        ..Projectile::default()
    };

    advance(&mut game_over, InputFrame::default());

    assert_eq!(game_over.state, GameState::GameOver);
    assert_eq!(game_over.progression.score, 25);
    assert_eq!(game_over.progression.best_score, 90);
}
