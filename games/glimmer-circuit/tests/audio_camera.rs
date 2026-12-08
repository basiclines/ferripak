use glimmer_circuit::{
    fx_audio::{
        FxAudio,
        camera::{self, CameraMode, CameraRig, CoreCameraMode},
        synth::{self, Wave},
    },
    gameplay::{
        GameEvent, GameEventKind, GameMode, GameSnapshot,
        entities::{Direction, Position},
    },
};

fn event(kind: GameEventKind, tick: u32, entity: u8, value: u32) -> GameEvent {
    GameEvent {
        kind,
        tick,
        entity,
        value,
    }
}

fn snapshot(mode: GameMode) -> GameSnapshot {
    GameSnapshot {
        run: glimmer_circuit::gameplay::state::RunSnapshot {
            mode,
            ..Default::default()
        },
        player: glimmer_circuit::gameplay::state::PlayerSnapshot {
            position: Position::tile(20, 2),
            heading: Direction::East,
            ..Default::default()
        },
        objectives: glimmer_circuit::gameplay::state::ObjectiveSnapshot {
            gate_position: Position::tile(2, 18),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn each_gameplay_event_has_a_deterministic_bounded_cue_or_is_silent() {
    use GameEventKind as Kind;
    let mappings = [
        (Kind::RunStarted, 0, true),
        (Kind::AttractStarted, 0, true),
        (Kind::AttractLooped, 0, true),
        (Kind::TickAdvanced, 0, false),
        (Kind::PlayerMoved, 0, false),
        (Kind::DewCollected, 0, true),
        (Kind::ComboChanged, 3, true),
        (Kind::RibbonPlaced, 0, true),
        (Kind::RibbonExpired, 0, true),
        (Kind::HunterRedirected, 0, true),
        (Kind::GateCharged, 3, true),
        (Kind::GateOpened, 0, false),
        (Kind::WaveCleared, 0, true),
        (Kind::WaveStarted, 0, true),
        (Kind::StageCleared, 0, false),
        (Kind::StageStarted, 0, true),
        (Kind::NearMiss, 0, true),
        (Kind::Hit, 0, true),
        (Kind::Respawned, 0, true),
        (Kind::GameOver, 0, true),
        (Kind::Paused, 0, true),
        (Kind::Resumed, 0, true),
        (Kind::WardenTelegraph, 0, true),
        (Kind::WardenPlateDisabled, 0, true),
        (Kind::WardenDefeated, 0, true),
    ];

    for (tick, (kind, value, audible)) in mappings.into_iter().enumerate() {
        let event = event(kind, tick as u32, 0, value);
        let first = synth::request_for(event);
        assert_eq!(
            first,
            synth::request_for(event),
            "{kind:?} is deterministic"
        );
        assert_eq!(first.iter().flatten().next().is_some(), audible, "{kind:?}");
        assert!(first.iter().flatten().all(|cue| {
            cue.duration_ms > 0
                && cue.duration_ms <= 240
                && cue.volume > 0.0
                && cue.volume <= 0.10
                && (cue.wave == Wave::Noise || cue.from_hz > 0)
        }));
    }
    assert!(synth::request_for(event(Kind::ComboChanged, 0, 0, 1))[0].is_none());
}

#[test]
fn scheduler_cools_repeated_events_and_bounds_voices_and_peak_gain() {
    use GameEventKind as Kind;
    let mut audio = FxAudio::default();
    let first = audio.schedule(&[event(Kind::NearMiss, 10, 0, 0)]);
    assert_eq!(first.len(), 1);
    assert!(
        audio
            .schedule(&[event(Kind::NearMiss, 20, 0, 0)])
            .is_empty()
    );
    assert_eq!(audio.schedule(&[event(Kind::NearMiss, 40, 0, 0)]).len(), 1);

    let another_hunter = audio.schedule(&[event(Kind::NearMiss, 41, 1, 0)]);
    assert_eq!(another_hunter.len(), 1, "cooldowns are tracked per hunter");

    for tick in 50..90 {
        let batch = audio.schedule(&[
            event(Kind::Hit, tick, 0, 0),
            event(Kind::WardenTelegraph, tick, 0, 0),
            event(Kind::RibbonPlaced, tick, 0, 0),
        ]);
        assert!(batch.len() <= 2);
        assert!(audio.active_voices() <= 8);
        assert!(audio.tracked_gain() <= 0.65);
        assert!(batch.iter().all(|cue| cue.duration_ms <= 240));
    }
}

#[test]
fn clear_and_combo_stingers_are_spaced_and_combo_milestones_do_not_repeat() {
    use GameEventKind as Kind;
    let mut audio = FxAudio::default();
    let clear = event(Kind::WaveCleared, 100, 0, 0);
    assert_eq!(audio.schedule(&[clear]).iter().next().unwrap().from_hz, 523);
    assert_eq!(audio.schedule(&[]).iter().next().unwrap().from_hz, 659);
    assert_eq!(audio.schedule(&[]).iter().next().unwrap().from_hz, 784);

    let mut audio = FxAudio::default();
    assert_eq!(
        audio.schedule(&[event(Kind::ComboChanged, 1, 0, 2)]).len(),
        1
    );
    assert!(
        audio
            .schedule(&[event(Kind::ComboChanged, 2, 0, 2)])
            .is_empty()
    );
    assert_eq!(
        audio.schedule(&[event(Kind::ComboChanged, 3, 0, 3)]).len(),
        1
    );
}

#[test]
fn combo_milestones_restart_after_the_gameplay_timeout() {
    use GameEventKind as Kind;
    let mut audio = FxAudio::default();
    assert_eq!(
        audio.schedule(&[event(Kind::ComboChanged, 1, 0, 2)]).len(),
        1
    );
    assert_eq!(
        audio.schedule(&[event(Kind::ComboChanged, 2, 0, 3)]).len(),
        1
    );

    for tick in 3..=123 {
        audio.schedule(&[event(Kind::TickAdvanced, tick, 0, 0)]);
    }

    audio.schedule(&[event(Kind::DewCollected, 123, 0, 0)]);
    assert_eq!(
        audio
            .schedule(&[event(Kind::ComboChanged, 124, 0, 2)])
            .len(),
        1,
        "a fresh combo should replay its milestone after the timeout"
    );
    assert!(
        audio
            .schedule(&[event(Kind::ComboChanged, 125, 0, 2)])
            .is_empty(),
        "the restarted milestone should still be deduplicated"
    );
}

#[test]
fn camera_selection_obeys_toggle_and_core_option_precedence() {
    use camera::mode_for_input;
    assert_eq!(
        mode_for_input(CameraMode::ArcadeOverhead, true, None),
        CameraMode::DynamicChase
    );
    assert_eq!(
        mode_for_input(CameraMode::DynamicChase, true, Some(CoreCameraMode::Wide)),
        CameraMode::ArcadeOverhead
    );
    assert_eq!(
        mode_for_input(
            CameraMode::ArcadeOverhead,
            false,
            Some(CoreCameraMode::Chase)
        ),
        CameraMode::DynamicChase
    );
}

#[test]
fn prepared_camera_intent_uses_gameplay_toggle_mode_and_keeps_visuals_read_only() {
    let playing = snapshot(GameMode::Playing);
    camera::reset();
    assert_eq!(
        camera::intent_for(&snapshot(GameMode::Attract)).mode,
        CameraMode::ArcadeOverhead
    );
    camera::prepare(&playing, CameraMode::ArcadeOverhead, false, &[]);
    let arcade = camera::intent_for(&playing);
    assert_eq!(arcade.mode, CameraMode::ArcadeOverhead);
    assert_eq!(arcade.focus_x, 11 * 6_000);

    camera::prepare(&playing, CameraMode::DynamicChase, false, &[]);
    let chase = camera::intent_for(&playing);
    assert_eq!(chase.mode, CameraMode::DynamicChase);
    assert_ne!(chase.focus_x, arcade.focus_x);
    camera::reset();
}

#[test]
fn dynamic_camera_tracks_with_a_bounded_spring_and_stays_still_when_paused() {
    let playing = snapshot(GameMode::Playing);
    let mut rig = CameraRig::default();
    let mut frame = rig.update(&playing, CameraMode::DynamicChase, None, false, &[]);
    for _ in 0..60 {
        frame = rig.update(&playing, CameraMode::DynamicChase, None, false, &[]);
    }
    let center_x = 11 * 6_000;
    let center_y = 10 * 6_000;
    assert!((frame.focus_x - center_x).abs() <= 9_000);
    assert!((frame.focus_y - center_y).abs() <= 9_000);
    assert!(frame.bank.abs() <= 0.1);
    assert!(frame.motion_enabled);

    let paused = snapshot(GameMode::Paused);
    let still = rig.update(&paused, CameraMode::DynamicChase, None, false, &[]);
    assert!(!still.motion_enabled);
    assert_eq!((still.focus_x, still.focus_y), (center_x, center_y));
    assert_eq!(still.bank, 0.0);
    assert_eq!(still.shake, 0.0);
}

#[test]
fn reduced_motion_suppresses_shake_and_stage_sweeps() {
    use GameEventKind as Kind;
    let hit = event(Kind::Hit, 1, 0, 0);
    let mut rig = CameraRig::default();
    let reduced = rig.update(
        &snapshot(GameMode::Playing),
        CameraMode::DynamicChase,
        None,
        true,
        &[hit],
    );
    assert_eq!(reduced.shake, 0.0);
    assert!(!reduced.motion_enabled);

    let clear = snapshot(GameMode::StageClear);
    let mut rig = CameraRig::default();
    let first = rig.update(&clear, CameraMode::DynamicChase, None, false, &[]);
    let next = rig.update(&clear, CameraMode::DynamicChase, None, false, &[]);
    assert!(first.sweep && next.sweep);
    assert_ne!(first.focus_x, next.focus_x);
    let reduced_clear = rig.update(&clear, CameraMode::DynamicChase, None, true, &[]);
    assert!(!reduced_clear.sweep);
    assert_eq!(reduced_clear.bank, 0.0);
}
