use starfall_bastion::gameplay::entities::{Enemy, EnemyKind, Projectile};
use starfall_bastion::gameplay::physics::{
    PLAYER_MAX_SPEED_Q16, RAIL_LIMIT_Q16, formation_speed_q16,
};
use starfall_bastion::gameplay::rules::{
    BEAM_TRAVEL_TICKS, GameEventKind, InputFrame, SHIELD_ROW_SPACING_Q8, SHIELD_Z_Q8, advance,
};
use starfall_bastion::gameplay::stages::{
    FORMATION_WAVE_SPEED_Q16, LEADER_WAVE, attack_interval, definition, spawn_wave,
};
use starfall_bastion::gameplay::state::SHIELD_COLUMNS;
use starfall_bastion::gameplay::{GameSnapshot, GameState, Polarity};

fn empty_run() -> GameSnapshot {
    let mut game = GameSnapshot::new_run(0);
    game.entities.enemies = [Enemy::default(); 56];
    game
}

fn queue_prism_kill(game: &mut GameSnapshot) {
    game.entities.enemies[0] = Enemy {
        active: true,
        kind: EnemyKind::Prism,
        hit_points: 1,
        x_q8: 0,
        z_q8: 0,
        ..Enemy::default()
    };
    game.entities.player_bolts[0] = Projectile {
        active: true,
        x_q8: 0,
        z_q8: -108,
        vz_q8: 108,
        lifetime: 20,
        ..Projectile::default()
    };
}

#[test]
fn rail_motion_accelerates_and_stops_at_the_clamp() {
    let mut game = empty_run();
    for _ in 0..100 {
        advance(
            &mut game,
            InputFrame {
                move_x: 127,
                ..InputFrame::default()
            },
        );
    }

    assert_eq!(game.player.interceptor_x_q16, RAIL_LIMIT_Q16);
    assert_eq!(game.player.interceptor_velocity_q16, 0);
    assert_eq!(PLAYER_MAX_SPEED_Q16, 20_972);
}

#[test]
fn held_fire_respects_the_seven_tick_cadence_and_three_bolt_pool() {
    let mut game = empty_run();
    game.entities.enemies[0] = Enemy {
        active: true,
        kind: EnemyKind::Prism,
        hit_points: 1,
        x_q8: 6 * 256,
        z_q8: 10 * 256,
        ..Enemy::default()
    };
    let mut shot_ticks = Vec::new();
    for _ in 0..18 {
        let events = advance(
            &mut game,
            InputFrame {
                fire: true,
                ..InputFrame::default()
            },
        );
        shot_ticks.extend(
            events
                .iter()
                .filter(|event| event.kind == GameEventKind::ShotFired)
                .map(|event| event.tick),
        );
    }
    assert_eq!(shot_ticks, [1, 8, 15]);
    assert!(game.active_player_bolt_count() <= 3);
}

#[test]
fn shield_cells_take_individual_damage_and_matching_phase_absorbs_bolts() {
    let mut shield_test = empty_run();
    let cell = 0;
    shield_test.entities.shield[cell] = 2;
    shield_test.entities.enemy_bolts[0] = Projectile {
        active: true,
        x_q8: -6 * 256,
        z_q8: SHIELD_Z_Q8 + 20,
        vz_q8: -33,
        lifetime: 20,
        ..Projectile::default()
    };
    let events = advance(&mut shield_test, InputFrame::default());
    assert_eq!(shield_test.entities.shield[cell], 1);
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::ShieldDamaged)
    );

    let mut phase_test = empty_run();
    phase_test.entities.shield = [0; 35];
    phase_test.entities.enemy_bolts[0] = Projectile {
        active: true,
        polarity: Polarity::Solar,
        x_q8: 0,
        z_q8: SHIELD_Z_Q8 + 20,
        vz_q8: -33,
        lifetime: 20,
        ..Projectile::default()
    };
    let events = advance(&mut phase_test, InputFrame::default());
    assert_eq!(phase_test.player.beam_charge, 12);
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::MatchingAbsorption)
    );
}

#[test]
fn shield_impact_uses_spatial_row_and_column_not_tick() {
    let row = 2;
    let column = 5;
    let cell = row * SHIELD_COLUMNS + column;
    let x_q8 = 3 * 256;
    let row_z_q8 = SHIELD_Z_Q8 - row as i16 * SHIELD_ROW_SPACING_Q8;
    for tick in [0, 37] {
        let mut game = empty_run();
        game.tick = tick;
        game.entities.shield[cell] = 2;
        game.entities.enemy_bolts[0] = Projectile {
            active: true,
            x_q8,
            z_q8: row_z_q8 + 20,
            vz_q8: -33,
            lifetime: 20,
            ..Projectile::default()
        };

        let events = advance(&mut game, InputFrame::default());
        assert_eq!(game.entities.shield[cell], 1);
        assert!(events.iter().any(|event| {
            event.kind == GameEventKind::ShieldDamaged && event.value == cell as u32
        }));
    }
}

#[test]
fn matching_absorption_does_not_decay_charge_on_the_same_tick() {
    let mut game = empty_run();
    game.tick = 119;
    game.entities.enemy_bolts[0] = Projectile {
        active: true,
        polarity: Polarity::Solar,
        x_q8: 0,
        z_q8: SHIELD_Z_Q8 + 20,
        vz_q8: -33,
        lifetime: 20,
        ..Projectile::default()
    };

    advance(&mut game, InputFrame::default());

    assert_eq!(game.tick, 120);
    assert_eq!(game.player.beam_charge, 12);
}

#[test]
fn combo_expiry_clears_age_before_the_next_kill() {
    let mut game = empty_run();
    game.combat.combo_age = 90;
    game.combat.combo_multiplier = 5;
    game.entities.enemies[0] = Enemy {
        active: true,
        kind: EnemyKind::Prism,
        hit_points: 1,
        x_q8: 0,
        z_q8: 0,
        ..Enemy::default()
    };

    advance(&mut game, InputFrame::default());
    assert_eq!(game.combat.combo_age, 0);
    assert_eq!(game.combat.combo_multiplier, 1);

    queue_prism_kill(&mut game);
    let events = advance(&mut game, InputFrame::default());
    let kill = events
        .iter()
        .find(|event| event.kind == GameEventKind::EnemyKilled)
        .unwrap();
    assert_eq!(kill.value, 10);
    assert_eq!(game.combat.combo_multiplier, 1);
}

#[test]
fn consecutive_kills_inside_the_window_increase_the_combo() {
    let mut game = empty_run();
    game.entities.enemies[1] = Enemy {
        active: true,
        kind: EnemyKind::Needle,
        hit_points: 1,
        x_q8: 6 * 256,
        z_q8: 10 * 256,
        ..Enemy::default()
    };
    queue_prism_kill(&mut game);

    advance(&mut game, InputFrame::default());
    queue_prism_kill(&mut game);
    let events = advance(&mut game, InputFrame::default());

    let kill = events
        .iter()
        .find(|event| event.kind == GameEventKind::EnemyKilled)
        .unwrap();
    assert_eq!(kill.value, 20);
    assert_eq!(game.combat.combo_multiplier, 2);
}

#[test]
fn missed_shot_clears_combo_before_the_next_kill() {
    let mut game = empty_run();
    game.combat.combo_age = 40;
    game.combat.combo_multiplier = 4;
    queue_prism_kill(&mut game);
    game.entities.player_bolts[0] = Projectile {
        active: true,
        x_q8: 0,
        z_q8: 18 * 256,
        vz_q8: 108,
        lifetime: 1,
        ..Projectile::default()
    };

    advance(&mut game, InputFrame::default());
    assert_eq!(game.combat.combo_age, 0);
    assert_eq!(game.combat.combo_multiplier, 1);

    queue_prism_kill(&mut game);
    let events = advance(&mut game, InputFrame::default());
    let kill = events
        .iter()
        .find(|event| event.kind == GameEventKind::EnemyKilled)
        .unwrap();
    assert_eq!(kill.value, 10);
    assert_eq!(game.combat.combo_multiplier, 1);
}

#[test]
fn a_full_beam_clears_its_enemy_lane_and_shield_column() {
    let mut game = empty_run();
    game.player.beam_charge = 100;
    let lane_start_x_q8 =
        -((formation_speed_q16(&game) >> 8) * i32::from(BEAM_TRAVEL_TICKS)) as i16;
    for slot in 0..3 {
        game.entities.enemies[slot] = Enemy {
            active: true,
            kind: EnemyKind::Prism,
            hit_points: 1,
            x_q8: lane_start_x_q8,
            z_q8: slot as i16 * 256,
            ..Enemy::default()
        };
    }
    game.entities.enemies[3] = Enemy {
        active: true,
        kind: EnemyKind::Needle,
        hit_points: 1,
        x_q8: 5 * 256,
        z_q8: 4 * 256,
        ..Enemy::default()
    };
    let mut events = advance(
        &mut game,
        InputFrame {
            beam: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(game.player.beam_charge, 0);
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::BeamFired)
    );
    assert!(
        !events
            .iter()
            .any(|event| event.kind == GameEventKind::BeamKilled)
    );
    assert_eq!(game.entities.shield[3], 2);
    assert_eq!(game.active_enemy_count(), 4);
    assert_eq!(game.progression.score, 0);

    for _ in 0..BEAM_TRAVEL_TICKS {
        events = advance(&mut game, InputFrame::default());
    }

    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::BeamKilled)
    );
    assert_eq!(game.entities.shield[3], 0);
    assert_eq!(game.active_enemy_count(), 1);
    assert_eq!(game.progression.score, 12);
}

#[test]
fn pause_freezes_the_simulation_and_stage_clear_advances_to_the_next_wave() {
    let mut paused = GameSnapshot::new_run(0);
    let before = paused;
    advance(
        &mut paused,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(paused.state, GameState::Paused);
    let paused_snapshot = paused;
    advance(&mut paused, InputFrame::default());
    assert_eq!(paused, paused_snapshot);
    advance(
        &mut paused,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(paused.state, GameState::Playing);
    assert_eq!(paused.tick, before.tick);

    let mut cleared = empty_run();
    let events = advance(&mut cleared, InputFrame::default());
    assert_eq!(cleared.state, GameState::StageClear);
    assert_eq!(cleared.progression.state_timer, 60);
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::WaveCleared)
    );
    advance(
        &mut cleared,
        InputFrame {
            confirm: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(
        (
            cleared.state,
            cleared.progression.stage,
            cleared.progression.wave
        ),
        (GameState::Playing, 1, 2)
    );
    assert_eq!(cleared.player.invulnerability, 45);
    assert_eq!(cleared.active_enemy_count(), 40);
}

#[test]
fn phase_edges_survive_the_title_transition_for_eight_ticks_only() {
    let mut game = GameSnapshot::default();
    advance(
        &mut game,
        InputFrame {
            phase_toggle: true,
            ..InputFrame::default()
        },
    );
    for _ in 0..6 {
        advance(&mut game, InputFrame::default());
    }
    advance(
        &mut game,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(game.state, GameState::Playing);
    assert_eq!(game.player.polarity, Polarity::Void);
    assert_eq!(game.player.phase_buffer, 0);

    let mut expired = GameSnapshot::default();
    advance(
        &mut expired,
        InputFrame {
            phase_toggle: true,
            ..InputFrame::default()
        },
    );
    for _ in 0..8 {
        advance(&mut expired, InputFrame::default());
    }
    assert_eq!(expired.player.phase_buffer, 0);
    advance(
        &mut expired,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(expired.player.polarity, Polarity::Solar);
}

#[test]
fn leader_clear_repairs_cover_and_game_over_follows_the_last_hit() {
    let mut leader_clear = empty_run();
    leader_clear.progression.wave = 4;
    leader_clear.entities.shield = [0; 35];
    let events = advance(&mut leader_clear, InputFrame::default());
    assert!(
        events
            .iter()
            .any(|event| event.kind == GameEventKind::StageCleared)
    );
    assert_eq!(leader_clear.entities.shield[..3], [2, 1, 0]);
    advance(
        &mut leader_clear,
        InputFrame {
            confirm: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(
        (
            leader_clear.progression.stage,
            leader_clear.progression.wave
        ),
        (2, 1)
    );

    let mut game_over = empty_run();
    game_over.entities.shield = [0; 35];
    game_over.progression.lives = 1;
    game_over.entities.enemy_bolts[0] = Projectile {
        active: true,
        polarity: Polarity::Void,
        x_q8: 0,
        z_q8: SHIELD_Z_Q8 + 20,
        vz_q8: -33,
        lifetime: 20,
        ..Projectile::default()
    };
    advance(&mut game_over, InputFrame::default());
    assert_eq!(game_over.state, GameState::GameOver);
    assert_eq!(game_over.progression.lives, 0);
}

#[test]
fn stage_generation_is_seeded_and_has_the_researched_first_wave_size() {
    let mut left = GameSnapshot::new_run(0);
    let mut right = GameSnapshot::new_run(0);
    assert_eq!(definition(1, 1).enemy_count, 40);
    assert_eq!(left.entities.enemies, right.entities.enemies);

    left.progression.wave = 2;
    right.progression.wave = 2;
    spawn_wave(&mut left);
    spawn_wave(&mut right);
    assert_eq!(left.entities.enemies, right.entities.enemies);
    assert_eq!(left.formation.rng, right.formation.rng);
}

#[test]
fn stage_two_progression_counts_the_leader_wave() {
    let first_stage = GameSnapshot::new_run(0);
    let mut second_stage = GameSnapshot::new_run(0);
    second_stage.progression.stage = 2;
    spawn_wave(&mut second_stage);

    assert_eq!(
        second_stage.active_enemy_count(),
        definition(2, 1).enemy_count as usize
    );
    assert_eq!(
        attack_interval(&second_stage),
        attack_interval(&first_stage) - u32::from(LEADER_WAVE) * 2
    );
    assert_eq!(
        formation_speed_q16(&second_stage),
        formation_speed_q16(&first_stage) + i32::from(LEADER_WAVE) * FORMATION_WAVE_SPEED_Q16
    );
}
