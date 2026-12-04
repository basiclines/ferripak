use starfall_bastion::gameplay::entities::{Enemy, EnemyKind};
use starfall_bastion::gameplay::physics::{
    PLAYER_ACCELERATION_Q16, PLAYER_BRAKING_MAX_SPEED_Q16, PLAYER_MAX_SPEED_Q16, Q8_ONE,
    advance_interceptor, formation_speed_q16,
};
use starfall_bastion::gameplay::rules::{BEAM_TRAVEL_TICKS, GameEventKind, InputFrame, advance};
use starfall_bastion::gameplay::stages::{
    DIVE_INTERVAL_TICKS, DIVE_TRAVEL_TICKS, DIVE_WARNING_TICKS,
};
use starfall_bastion::gameplay::state::{
    ENEMY_CAPACITY, MAX_BEAM_CHARGE, SHIELD_COLUMNS, SHIELD_ROWS,
};
use starfall_bastion::gameplay::{GameSnapshot, GameState};

fn empty_run() -> GameSnapshot {
    let mut game = GameSnapshot::new_run(0);
    game.entities.enemies = [Enemy::default(); ENEMY_CAPACITY];
    game
}

fn enemy(kind: EnemyKind, x_q8: i16) -> Enemy {
    Enemy {
        active: true,
        kind,
        hit_points: 1,
        x_q8,
        ..Enemy::default()
    }
}

#[test]
fn opposing_input_uses_the_braking_precision_cap() {
    let mut game = empty_run();
    game.player.interceptor_velocity_q16 = PLAYER_MAX_SPEED_Q16;

    advance_interceptor(&mut game, -127);

    assert_eq!(
        game.player.interceptor_velocity_q16,
        PLAYER_BRAKING_MAX_SPEED_Q16
    );

    advance_interceptor(&mut game, -127);
    assert_eq!(
        game.player.interceptor_velocity_q16,
        PLAYER_BRAKING_MAX_SPEED_Q16 - PLAYER_ACCELERATION_Q16
    );
}

#[test]
fn beam_damages_its_firing_lane_after_eighteen_ticks() {
    let mut game = empty_run();
    game.player.beam_charge = MAX_BEAM_CHARGE;
    game.entities.enemies[0] = enemy(EnemyKind::Prism, 0);
    game.entities.enemies[1] = enemy(EnemyKind::Needle, 5 * Q8_ONE as i16);
    let lane_start_x_q8 =
        -((formation_speed_q16(&game) >> 8) * i32::from(BEAM_TRAVEL_TICKS)) as i16;
    game.entities.enemies[0].x_q8 = lane_start_x_q8;

    let fired = advance(
        &mut game,
        InputFrame {
            beam: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(game.player.beam_ticks_remaining, BEAM_TRAVEL_TICKS);
    assert!(
        fired
            .iter()
            .any(|event| event.kind == GameEventKind::BeamFired)
    );
    assert!(game.entities.enemies[0].active);
    assert_eq!(game.entities.shield[3], 2);

    for _ in 0..BEAM_TRAVEL_TICKS - 1 {
        let events = advance(
            &mut game,
            InputFrame {
                move_x: 127,
                ..InputFrame::default()
            },
        );
        assert!(
            !events
                .iter()
                .any(|event| event.kind == GameEventKind::BeamKilled)
        );
        assert!(game.entities.enemies[0].active);
    }
    assert_eq!(game.player.beam_ticks_remaining, 1);
    assert!(game.player.interceptor_x_q16 > 0);
    assert_eq!(game.player.beam_x_q8, 0);

    let impact = advance(&mut game, InputFrame::default());
    assert_eq!(game.player.beam_ticks_remaining, 0);
    assert_eq!(game.tick, u32::from(BEAM_TRAVEL_TICKS) + 1);
    assert!(!game.entities.enemies[0].active);
    assert!(game.entities.enemies[1].active);
    assert!(
        impact
            .iter()
            .any(|event| { event.kind == GameEventKind::BeamKilled && event.tick == game.tick })
    );
    for row in 0..SHIELD_ROWS {
        assert_eq!(game.entities.shield[row * SHIELD_COLUMNS + 3], 0);
    }
}

#[test]
fn dive_telegraph_is_emitted_once_at_warning_start() {
    let mut game = empty_run();
    game.tick = DIVE_INTERVAL_TICKS - 1;
    game.entities.enemies[0] = enemy(EnemyKind::Prism, 0);
    game.entities.enemies[0].z_q8 = 10 * Q8_ONE as i16;

    let events = advance(&mut game, InputFrame::default());
    assert_eq!(events.len(), 2);
    assert_eq!(events.as_slice()[0].kind, GameEventKind::TickAdvanced);
    assert_eq!(events.as_slice()[1].kind, GameEventKind::DiveTelegraph);
    assert_eq!(events.as_slice()[1].tick, DIVE_INTERVAL_TICKS);
    assert_eq!(events.as_slice()[1].value, 0);
    assert_eq!(
        game.entities.enemies[0].action_timer,
        DIVE_WARNING_TICKS + DIVE_TRAVEL_TICKS - 1
    );

    let warning_z = game.entities.enemies[0].z_q8;
    for _ in 0..DIVE_WARNING_TICKS - 1 {
        let events = advance(&mut game, InputFrame::default());
        assert!(
            !events
                .iter()
                .any(|event| event.kind == GameEventKind::DiveTelegraph)
        );
    }
    assert_eq!(game.entities.enemies[0].z_q8, warning_z);

    let events = advance(&mut game, InputFrame::default());
    assert!(
        !events
            .iter()
            .any(|event| event.kind == GameEventKind::DiveTelegraph)
    );
    assert_ne!(game.entities.enemies[0].z_q8, warning_z);
    assert_eq!(game.state, GameState::Playing);
}
