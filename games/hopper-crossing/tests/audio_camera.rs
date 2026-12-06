use hopper_crossing::{
    fx_audio::{
        camera::{CameraMode, CameraRig},
        synth::{self, FxAudio, Wave},
    },
    gameplay::{
        GameEvent, GameEventKind, GameMode, GameState,
        entities::{CELL_Q8, DOCK_ROW},
    },
};

fn event(kind: GameEventKind, tick: u32) -> GameEvent {
    GameEvent { kind, tick }
}

#[test]
fn event_cues_are_deterministic_bounded_and_cover_gameplay_feedback() {
    let mappings = [
        (GameEventKind::Hop, true),
        (GameEventKind::Paused, true),
        (GameEventKind::Resumed, true),
        (GameEventKind::Collision, true),
        (GameEventKind::LifeLost, true),
        (GameEventKind::Respawn, false),
        (GameEventKind::GameOver, true),
        (GameEventKind::NearMiss, true),
        (GameEventKind::Spark, true),
        (GameEventKind::DeliveryAttempt, false),
        (GameEventKind::Delivery, true),
        (GameEventKind::StageClear, true),
        (GameEventKind::StageStart, true),
        (GameEventKind::SubmergeTelegraph, true),
        (GameEventKind::SurgeStart, true),
        (GameEventKind::Rewind, true),
        (GameEventKind::AttractFinished, true),
    ];

    for (tick, (kind, audible)) in mappings.into_iter().enumerate() {
        let event = event(kind, tick as u32);
        let first = synth::cues(&[event]);
        let second = synth::cues(&[event]);
        assert_eq!(first, second, "{kind:?} maps deterministically");
        assert_eq!(!first.is_empty(), audible, "{kind:?} sound mapping");
        assert!(first.len() <= 2);
        assert!(first.iter().all(|cue| {
            cue.duration_ms <= 240
                && cue.duration_ms > 0
                && cue.volume > 0.0
                && cue.volume <= 0.10
                && (cue.wave == Wave::Noise || cue.from_hz > 0)
        }));
    }

    let collision = synth::cues(&[event(GameEventKind::Collision, 10)]);
    assert_eq!(collision.len(), 2);
    assert_eq!(
        collision.iter().map(|cue| cue.wave).collect::<Vec<_>>(),
        [Wave::Sine, Wave::Noise]
    );
}

#[test]
fn audio_scheduler_throttles_repeats_and_bounds_voice_budget() {
    let mut audio = FxAudio::default();
    assert_eq!(
        audio
            .schedule(&[event(GameEventKind::NearMiss, 1)], false)
            .len(),
        1
    );
    assert!(
        audio
            .schedule(&[event(GameEventKind::NearMiss, 2)], false)
            .is_empty()
    );
    assert_eq!(
        audio
            .schedule(&[event(GameEventKind::NearMiss, 9)], false)
            .len(),
        1
    );

    for tick in 10..20 {
        let batch = audio.schedule(&[event(GameEventKind::Collision, tick)], false);
        assert!(batch.len() <= 2);
        assert!(audio.active_voices() <= 8);
        assert!(audio.tracked_gain() <= 0.65);
    }
}

#[test]
fn delivery_stinger_arpeggiates_over_three_updates() {
    let mut audio = FxAudio::default();
    let first = audio.schedule(&[event(GameEventKind::Delivery, 4)], false);
    assert_eq!(first.iter().next().unwrap().from_hz, 523);
    audio.schedule(&[], false);
    audio.schedule(&[], false);
    let second = audio.schedule(&[], false);
    assert_eq!(second.iter().next().unwrap().from_hz, 659);
    audio.schedule(&[], false);
    audio.schedule(&[], false);
    let third = audio.schedule(&[], false);
    assert_eq!(third.iter().next().unwrap().from_hz, 784);
}

#[test]
fn camera_toggle_override_and_motion_states_are_consistent() {
    let mut state = GameState::new();
    let mut snapshot = state.snapshot();
    let mut rig = CameraRig::default();
    assert_eq!(rig.update(None, &snapshot).mode, CameraMode::ArcadeOverhead);
    state.camera_mode = hopper_crossing::gameplay::CameraMode::DynamicChase;
    snapshot = state.snapshot();
    assert_eq!(rig.update(None, &snapshot).mode, CameraMode::DynamicChase);
    assert_eq!(
        rig.update(Some(CameraMode::ArcadeOverhead), &snapshot).mode,
        CameraMode::ArcadeOverhead
    );
    assert_eq!(rig.update(None, &snapshot).mode, CameraMode::DynamicChase);

    let mut dynamic = CameraRig::default();
    let mut frame = dynamic.update(Some(CameraMode::DynamicChase), &snapshot);
    for _ in 0..40 {
        frame = dynamic.update(Some(CameraMode::DynamicChase), &snapshot);
    }
    assert!(frame.offset.iter().all(|offset| offset.abs() <= 0.55));
    assert!(frame.bank.abs() <= 0.1);

    let mut paused = snapshot;
    paused.session.mode = GameMode::Paused;
    paused.stage = 3;
    paused.timer_ticks = 0;
    let frame = dynamic.update(None, &paused);
    assert!(!frame.motion_enabled);
    assert!(!frame.wide);
    assert_eq!(frame.offset, [0.0, 0.0]);
    assert_eq!(frame.bank, 0.0);

    let mut clear = snapshot;
    clear.session.mode = GameMode::StageClear;
    let mut sweeping = CameraRig::default();
    let initial = sweeping.update(None, &clear);
    let mut frame = initial;
    for _ in 0..20 {
        frame = sweeping.update(None, &clear);
    }
    assert!(frame.sweep);
    assert!(frame.wide);
    assert_ne!(frame.offset, initial.offset);
}

#[test]
fn dynamic_chase_tracks_hops_then_recenters_and_arcade_stays_fixed() {
    let state = GameState::new();
    let mut snapshot = state.snapshot();
    snapshot.courier.position.x = 8;
    snapshot.courier.position.y = 10;
    snapshot.courier.current_q8 = (8 * CELL_Q8, 10 * CELL_Q8);

    let mut rig = CameraRig::default();
    let mut frame = rig.update(Some(CameraMode::DynamicChase), &snapshot);
    for _ in 0..40 {
        frame = rig.update(Some(CameraMode::DynamicChase), &snapshot);
    }
    assert!(frame.offset.iter().all(|offset| offset.abs() < 0.01));
    assert_eq!(frame.bank, 0.0);

    snapshot.hop_active = true;
    for _ in 0..10 {
        frame = rig.update(Some(CameraMode::DynamicChase), &snapshot);
    }
    assert_ne!(frame.offset, [0.0, 0.0]);
    assert_ne!(frame.bank, 0.0);
    assert!(frame.offset.iter().all(|offset| offset.abs() <= 0.55));

    snapshot.hop_active = false;
    for _ in 0..60 {
        rig.update(Some(CameraMode::DynamicChase), &snapshot);
    }
    frame = rig.update(Some(CameraMode::DynamicChase), &snapshot);
    assert!(frame.offset.iter().all(|offset| offset.abs() < 0.01));
    assert_eq!(frame.bank, 0.0);

    snapshot.hop_active = true;
    for _ in 0..10 {
        rig.update(Some(CameraMode::DynamicChase), &snapshot);
    }
    frame = rig.update(Some(CameraMode::ArcadeOverhead), &snapshot);
    assert_eq!(frame.focus, [5.0, 6.0]);
    assert_eq!(frame.offset, [0.0, 0.0]);
    assert_eq!(frame.bank, 0.0);
}

#[test]
fn dock_arrival_and_third_stage_surge_widen_dynamic_camera() {
    let state = GameState::new();
    let mut snapshot = state.snapshot();
    let mut rig = CameraRig::default();
    rig.update(Some(CameraMode::DynamicChase), &snapshot);

    snapshot.courier.position.y = DOCK_ROW - 1;
    snapshot.courier.hop_to_q8 = (5 * CELL_Q8, DOCK_ROW * CELL_Q8);
    snapshot.hop_active = true;
    let frame = rig.update(Some(CameraMode::DynamicChase), &snapshot);
    assert!(frame.wide);
    assert_eq!(frame.offset, [0.0, 0.0]);

    snapshot.courier.position.y = 0;
    snapshot.hop_active = false;
    snapshot.deliveries = 1;
    assert!(rig.update(Some(CameraMode::DynamicChase), &snapshot).wide);
    for _ in 0..29 {
        assert!(rig.update(Some(CameraMode::DynamicChase), &snapshot).wide);
    }
    assert!(!rig.update(Some(CameraMode::DynamicChase), &snapshot).wide);

    snapshot.stage = 3;
    snapshot.timer_ticks = 600;
    let frame = rig.update(Some(CameraMode::DynamicChase), &snapshot);
    assert!(frame.wide);
    assert!(!frame.sweep);

    snapshot.timer_ticks = 601;
    assert!(!rig.update(Some(CameraMode::DynamicChase), &snapshot).wide);
}
