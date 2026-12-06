use meteor_drift::gameplay::entities::{GravityCore, Meteor, MeteorSize, Shot};
use meteor_drift::gameplay::physics::{
    Q16_ONE, SHIP_SPEED_LIMIT, WORLD_HALF_EXTENT, apply_controls, move_entities,
};
use meteor_drift::gameplay::state::METEOR_CAPACITY;
use meteor_drift::gameplay::{GameEvent, GameMode, GameState, InputFrame, rules, stages};

fn meteor(id: u32, size: MeteorSize, x: i32, core: bool) -> Meteor {
    Meteor {
        active: true,
        size,
        has_core: core,
        id,
        x,
        y: 0,
        integrity: 1,
        ..Meteor::default()
    }
}

fn started_game() -> GameState {
    let mut state = GameState::default();
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Playing);
    state
}

#[test]
fn controls_apply_inertia_braking_speed_cap_and_world_wrap() {
    let mut skiff = Default::default();
    apply_controls(
        &mut skiff,
        InputFrame {
            thrust: true,
            turn: 1,
            ..InputFrame::default()
        },
    );
    assert_eq!(skiff.heading, 546);
    assert!(skiff.vx > 0);
    assert!(skiff.vy > 0);

    skiff.vx = 20_000;
    skiff.vy = 0;
    apply_controls(&mut skiff, InputFrame::default());
    assert!(skiff.vx <= SHIP_SPEED_LIMIT);
    assert!(skiff.vx > 0);

    let before = skiff.vx;
    apply_controls(
        &mut skiff,
        InputFrame {
            brake: true,
            ..InputFrame::default()
        },
    );
    assert!(skiff.vx < before);

    skiff.x = 24 * Q16_ONE - 1;
    skiff.vx = Q16_ONE;
    apply_controls(&mut skiff, InputFrame::default());
    assert!(skiff.x < -23 * Q16_ONE);
}

#[test]
fn wave_setup_and_corefront_are_deterministic() {
    assert_eq!(stages::opening_meteors(0), 4);
    assert_eq!(stages::opening_meteors(1), 4);
    assert_eq!(stages::opening_meteors(2), 6);
    assert_eq!(stages::opening_meteors(3), 8);
    assert_eq!(stages::opening_meteors(9), 10);
    assert!(stages::is_corefront(4));
    assert!(!stages::is_corefront(0));
    assert!(!stages::is_corefront(3));

    let first = started_game();
    let second = started_game();
    assert_eq!(first, second);
    assert_eq!(
        first
            .entities
            .meteors
            .iter()
            .filter(|item| item.active)
            .count(),
        4
    );
}

#[test]
fn spawned_meteors_follow_wave_and_corefront_speed_tuning() {
    let mut first_wave = started_game();
    assert_spawn_speeds_in_range(&first_wave, (1_180, 1_967), (1_180, 1_967), false);

    advance_to_next_wave(&mut first_wave, 19);
    assert_eq!(first_wave.wave, 20);
    assert_spawn_speeds_in_range(&first_wave, (1_593, 2_655), (1_593, 1_946), true);
}

fn advance_to_next_wave(state: &mut GameState, current_wave: u16) {
    state.wave = current_wave;
    state.entities.meteors.fill(Meteor::default());
    rules::step(state, InputFrame::default());
    for _ in 0..90 {
        rules::step(state, InputFrame::default());
    }
}

fn assert_spawn_speeds_in_range(
    state: &GameState,
    regular_range: (u32, u32),
    anchor_range: (u32, u32),
    expect_anchor: bool,
) {
    let meteors: Vec<_> = state
        .entities
        .meteors
        .iter()
        .filter(|item| item.active)
        .collect();
    assert_eq!(
        meteors.len(),
        stages::opening_meteors(state.wave) + usize::from(expect_anchor)
    );
    assert_eq!(
        meteors.iter().filter(|item| item.anchor).count(),
        usize::from(expect_anchor)
    );
    for meteor in meteors {
        let (minimum, maximum) = if meteor.anchor {
            anchor_range
        } else {
            regular_range
        };
        let speed_squared = i64::from(meteor.vx) * i64::from(meteor.vx)
            + i64::from(meteor.vy) * i64::from(meteor.vy);
        let minimum_squared = i64::from(minimum.saturating_sub(3)).pow(2);
        let maximum_squared = i64::from(maximum + 3).pow(2);
        assert!(
            speed_squared >= minimum_squared && speed_squared <= maximum_squared,
            "meteor speed outside {minimum}..={maximum}: ({}, {})",
            meteor.vx,
            meteor.vy
        );
    }
}

#[test]
fn shots_split_meteors_and_core_lensed_hits_reward_combo_charge() {
    let mut state = started_game();
    state.entities.meteors.fill(Meteor::default());
    state.entities.shots.fill(Shot::default());
    state.skiff.immunity = 90;
    state.next_entity_id = 3;
    state.entities.meteors[0] = meteor(1, MeteorSize::Large, 2 * Q16_ONE, true);
    state.entities.shots[0] = Shot {
        active: true,
        id: 2,
        vx: 15_729,
        ..Shot::default()
    };

    let impact = rules::step(&mut state, InputFrame::default());
    assert!(impact.events.contains(&GameEvent::MeteorHit));
    assert_eq!(state.score, 10);
    let fragments: Vec<_> = state
        .entities
        .meteors
        .iter()
        .filter(|item| item.active)
        .collect();
    assert_eq!(fragments.len(), 2);
    assert!(fragments.iter().all(|item| item.size == MeteorSize::Medium));
    assert_eq!(fragments.iter().filter(|item| item.has_core).count(), 1);

    state.skiff.hit_stop = 0;
    state.entities.meteors.fill(Meteor::default());
    state.entities.shots.fill(Shot::default());
    state.entities.meteors[0] = meteor(10, MeteorSize::Medium, Q16_ONE, true);
    state.entities.shots[0] = Shot {
        active: true,
        bent: true,
        id: 11,
        vx: 15_729,
        ..Shot::default()
    };
    state.next_entity_id = 12;
    let impact = rules::step(&mut state, InputFrame::default());
    assert!(impact.events.contains(&GameEvent::CoreReveal));
    assert_eq!(state.combat.combo, 2);
    assert_eq!(state.combat.burst_charge, 20);
    assert_eq!(state.score, 120);
    assert_eq!(
        state
            .entities
            .cores
            .iter()
            .filter(|item| item.active)
            .count(),
        1
    );
    assert_eq!(
        state
            .entities
            .meteors
            .iter()
            .filter(|item| item.active)
            .count(),
        2
    );
}

#[test]
fn shots_hit_meteors_across_the_wrapped_world_seam() {
    let mut state = started_game();
    state.entities.meteors.fill(Meteor::default());
    state.entities.shots.fill(Shot::default());
    state.skiff.immunity = 90;
    state.entities.meteors[0] = meteor(
        1,
        MeteorSize::Small,
        -WORLD_HALF_EXTENT + Q16_ONE / 2,
        false,
    );
    state.entities.shots[0] = Shot {
        active: true,
        id: 2,
        x: WORLD_HALF_EXTENT - 1,
        vx: Q16_ONE,
        ..Shot::default()
    };
    state.next_entity_id = 3;

    let snapshot = rules::step(&mut state, InputFrame::default());

    assert!(snapshot.events.contains(&GameEvent::MeteorHit));
    assert!(!state.entities.shots[0].active);
    assert_eq!(state.score, 170);
}

#[test]
fn shot_resolution_is_deterministic_when_entity_slots_differ_from_id_order() {
    fn resolve(shot_slots: [usize; 2], meteor_slots: [usize; 2]) -> (u32, u16, Vec<u32>) {
        let mut state = GameState {
            mode: GameMode::Playing,
            ..GameState::default()
        };
        state.skiff.immunity = 90;
        state.entities.shots[shot_slots[0]] = Shot {
            active: true,
            bent: true,
            id: 1,
            x: 4 * Q16_ONE,
            ..Shot::default()
        };
        state.entities.shots[shot_slots[1]] = Shot {
            active: true,
            id: 2,
            x: 4 * Q16_ONE,
            ..Shot::default()
        };
        state.entities.meteors[meteor_slots[0]] = meteor(10, MeteorSize::Small, 4 * Q16_ONE, false);
        state.entities.meteors[meteor_slots[1]] = meteor(20, MeteorSize::Small, 4 * Q16_ONE, false);
        state.entities.meteors[METEOR_CAPACITY - 2] =
            meteor(30, MeteorSize::Small, 12 * Q16_ONE, false);
        state.next_entity_id = 31;

        rules::step(&mut state, InputFrame::default());

        let remaining_meteors = state
            .entities
            .meteors
            .iter()
            .filter(|item| item.active)
            .map(|item| item.id)
            .collect();
        (state.score, state.combat.combo, remaining_meteors)
    }

    assert_eq!(resolve([0, 1], [0, 1]), resolve([31, 4], [79, 12]));
    assert_eq!(resolve([0, 1], [0, 1]), (235, 2, vec![30]));
}

#[test]
fn core_lens_bends_a_shot_across_the_wrapped_world_seam() {
    let mut state = started_game();
    state.entities.shots[0] = Shot {
        active: true,
        id: 1,
        x: WORLD_HALF_EXTENT - Q16_ONE / 5,
        vx: Q16_ONE,
        ..Shot::default()
    };
    state.entities.cores[0] = GravityCore {
        active: true,
        id: 2,
        x: -WORLD_HALF_EXTENT + Q16_ONE / 5,
        radius: 5 * Q16_ONE,
        lifetime: 100,
        ..GravityCore::default()
    };

    move_entities(&mut state);

    assert!(state.entities.shots[0].bent);
    assert!(state.entities.shots[0].vx > Q16_ONE);
}

#[test]
fn ship_collision_uses_wrapped_distance_across_world_seam() {
    let mut state = started_game();
    state.entities.meteors.fill(Meteor::default());
    state.entities.meteors[0] = meteor(
        1,
        MeteorSize::Small,
        -WORLD_HALF_EXTENT + Q16_ONE / 5,
        false,
    );
    state.skiff.x = WORLD_HALF_EXTENT - Q16_ONE / 5;
    state.skiff.immunity = 0;
    state.arena.radius = WORLD_HALF_EXTENT + Q16_ONE;

    let snapshot = rules::step(&mut state, InputFrame::default());

    assert!(snapshot.events.contains(&GameEvent::ShipLoss));
    assert_eq!(state.lives, 2);
}

#[test]
fn start_pauses_and_resumes_without_advancing_the_simulation() {
    let mut state = started_game();
    state.entities.meteors[0] = meteor(99, MeteorSize::Small, 5 * Q16_ONE, false);
    rules::step(&mut state, InputFrame::default());
    let timer_before = state.arena.wave_tick;
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Paused);
    for _ in 0..10 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.arena.wave_tick, timer_before);
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Playing);
}

#[test]
fn safe_ring_costs_a_life_and_clear_advances_to_the_next_wave() {
    let mut state = started_game();
    state.entities.meteors.fill(Meteor::default());
    state.entities.meteors[0] = meteor(50, MeteorSize::Small, 5 * Q16_ONE, false);
    state.lives = 1;
    state.skiff.x = 19 * Q16_ONE;
    let snapshot = rules::step(&mut state, InputFrame::default());
    assert!(snapshot.events.contains(&GameEvent::ShipLoss));
    assert_eq!(state.lives, 0);
    assert_eq!(state.mode, GameMode::GameOver);

    state.mode = GameMode::Playing;
    state.entities.meteors.fill(Meteor::default());
    state.lives = 3;
    state.skiff.immunity = 90;
    let clear = rules::step(&mut state, InputFrame::default());
    assert!(clear.events.contains(&GameEvent::WaveClear));
    assert_eq!(state.mode, GameMode::StageClear);
    assert_eq!(state.score, 100);
    for _ in 0..90 {
        rules::step(&mut state, InputFrame::default());
    }
    assert_eq!(state.mode, GameMode::Playing);
    assert_eq!(state.wave, 2);
    assert_eq!(
        state
            .entities
            .meteors
            .iter()
            .filter(|item| item.active)
            .count(),
        6
    );
}

#[test]
fn game_over_reset_hold_cannot_relaunch_attract_until_fresh_press() {
    let mut state = GameState {
        mode: GameMode::GameOver,
        ..GameState::default()
    };
    let held = InputFrame {
        select: true,
        start: true,
        fire: true,
        ..InputFrame::default()
    };
    for _ in 0..60 {
        rules::step(&mut state, held);
    }
    assert_eq!(state.mode, GameMode::Attract);
    assert_eq!(state.score, 0);

    rules::step(&mut state, held);
    assert_eq!(state.mode, GameMode::Attract);

    rules::step(&mut state, InputFrame::default());
    rules::step(
        &mut state,
        InputFrame {
            start: true,
            ..InputFrame::default()
        },
    );
    assert_eq!(state.mode, GameMode::Playing);
}

#[test]
fn select_start_hold_during_stage_clear_does_not_count_toward_game_over_reset() {
    let mut state = started_game();
    state.mode = GameMode::StageClear;
    state.bot.decision_timer = 0;
    let held = InputFrame {
        select: true,
        start: true,
        ..InputFrame::default()
    };

    for _ in 0..59 {
        rules::step(&mut state, held);
    }
    assert_eq!(state.bot.decision_timer, 0);

    state.mode = GameMode::GameOver;
    for _ in 0..59 {
        rules::step(&mut state, held);
    }
    assert_eq!(state.mode, GameMode::GameOver);
    assert_eq!(state.bot.decision_timer, 59);

    rules::step(&mut state, held);
    assert_eq!(state.mode, GameMode::Attract);
}
