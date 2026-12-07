use ferripak::{CameraMode as CoreCameraMode, button};
use tetrad_well::{
    fx_audio::{
        FxAudio,
        camera::{CameraMode, CameraRig},
        synth::{MAX_CUES_PER_FRAME, Synthesizer, cues_for_events},
    },
    gameplay::{
        Gameplay,
        entities::{GameEvent, GameSnapshot, Gravity},
    },
    visuals::{FxQuality, effects::VisualEffects},
};

const EVENTS: [GameEvent; 12] = [
    GameEvent::Moved,
    GameEvent::ShardRotated,
    GameEvent::Held,
    GameEvent::GravityChanged,
    GameEvent::Shockwave,
    GameEvent::HardDrop,
    GameEvent::Locked,
    GameEvent::LayerCleared,
    GameEvent::Cascade,
    GameEvent::StageAdvanced,
    GameEvent::Paused,
    GameEvent::GameOver,
];

#[test]
fn each_game_event_has_a_deterministic_bounded_sound_mapping() {
    for event in EVENTS {
        let first = cues_for_events(event.flag(), 4);
        let second = cues_for_events(event.flag(), 4);
        let snapshot = GameSnapshot {
            combo: 4,
            ..GameSnapshot::default()
        };
        let mut fx_audio = FxAudio::new();
        let dispatched = fx_audio.update(event.flag(), &snapshot, 0, false, None);
        assert_eq!(first, second, "{event:?} mapping is deterministic");
        assert_eq!(first, dispatched, "{event:?} reaches the audio scheduler");
        assert!(first.len() <= MAX_CUES_PER_FRAME);
        if event == GameEvent::Paused {
            assert!(first.is_empty());
            continue;
        }
        assert!(!first.is_empty(), "{event:?} should be audible");
        for cue in first.iter() {
            assert!(cue.seconds > 0.0 && cue.seconds <= 0.8);
            assert!(cue.volume > 0.0 && cue.volume <= 0.28);
            assert!(cue.from_hz >= 0.0 && cue.to_hz >= 0.0);
            assert!(cue.from_hz <= 1_000.0 && cue.to_hz <= 1_000.0);
        }
    }
}

#[test]
fn movement_ticks_are_coalesced_and_active_voices_never_exceed_eight() {
    let mut synth = Synthesizer::default();
    assert_eq!(synth.update(GameEvent::Moved.flag(), 0, false).len(), 1);
    for _ in 0..3 {
        assert!(synth.update(GameEvent::Moved.flag(), 0, false).is_empty());
    }
    assert_eq!(synth.update(GameEvent::Moved.flag(), 0, false).len(), 1);

    let all_events = EVENTS.iter().fold(0, |flags, event| flags | event.flag());
    for _ in 0..120 {
        let scheduled = synth.update(all_events, 255, false);
        assert!(scheduled.len() <= MAX_CUES_PER_FRAME);
        assert!(synth.active_voice_count() <= 8);
        assert!(synth.active_peak_gain() <= 0.8);
    }
    assert!(synth.update(all_events, 0, true).is_empty());
}

#[test]
fn camera_toggle_is_edge_triggered_and_core_preference_wins() {
    let mut camera = CameraRig::new();
    let snapshot = GameSnapshot::default();

    camera.update(&snapshot, 0, button::L3, None, false);
    assert_eq!(camera.mode(), CameraMode::Showcase);
    camera.update(&snapshot, 0, button::L3, None, false);
    assert_eq!(camera.mode(), CameraMode::Showcase);
    camera.update(&snapshot, 0, 0, Some(CoreCameraMode::Wide), false);
    assert_eq!(camera.mode(), CameraMode::Arcade);
    camera.update(&snapshot, 0, 0, Some(CoreCameraMode::Chase), false);
    assert_eq!(camera.mode(), CameraMode::Showcase);
    camera.update(&snapshot, 0, 0, None, false);
    assert_eq!(camera.mode(), CameraMode::Showcase);
}

#[test]
fn arcade_stays_stable_while_showcase_eases_toward_the_active_gravity_face() {
    let mut snapshot = GameSnapshot::default();
    let mut camera = CameraRig::new();
    let arcade = camera.update(&snapshot, 0, 0, None, false);
    snapshot.gravity = Gravity::NegativeZ;
    let still_arcade = camera.update(&snapshot, 0, 0, None, false);
    assert_eq!(arcade.position, still_arcade.position);
    assert_eq!(arcade.target, still_arcade.target);

    camera.update(&snapshot, 0, button::L3, None, false);
    let initial_x = camera
        .update(&snapshot, 0, button::L3, None, false)
        .position[0];
    assert_ne!(initial_x, -14.0);
    for _ in 0..80 {
        camera.update(&snapshot, 0, 0, None, false);
    }
    assert!((camera.pose().position[0] + 14.0).abs() < 0.2);
}

#[test]
fn reduced_motion_suppresses_shake_sweeps_and_event_particles() {
    let snapshot = GameSnapshot::default();
    let mut camera = CameraRig::new();
    let events = GameEvent::HardDrop.flag() | GameEvent::StageAdvanced.flag();
    camera.update(&snapshot, events, 0, None, true);
    assert_eq!(camera.shake_frames(), 0);
    assert_eq!(camera.sweep_frames(), 0);
    camera.update(&snapshot, events, 0, None, false);
    assert!(camera.shake_frames() > 0);
    assert!(camera.sweep_frames() > 0);

    let mut effects = VisualEffects::default();
    effects.update(
        GameEvent::Shockwave.flag(),
        &snapshot,
        FxQuality::Ultra,
        false,
    );
    assert!(effects.particle_count() > 0);
    effects.update(
        GameEvent::Shockwave.flag(),
        &snapshot,
        FxQuality::Ultra,
        true,
    );
    assert_eq!(effects.particle_count(), 0);
    assert_eq!(effects.flash_alpha(), 0);
}

#[test]
fn quality_presets_bound_particle_bursts_without_hiding_the_landing_guide() {
    let mut gameplay = Gameplay::new();
    gameplay.start_run(17);
    let snapshot = gameplay.snapshot();
    assert!(snapshot.ghost.is_some());

    let mut counts = Vec::new();
    for quality in FxQuality::ALL {
        let mut effects = VisualEffects::default();
        effects.update(
            EVENTS.iter().fold(0, |flags, event| flags | event.flag()),
            &snapshot,
            quality,
            false,
        );
        assert!(effects.particle_count() <= quality.particle_budget());
        counts.push(effects.particle_count());
    }
    assert!(counts.windows(2).all(|pair| pair[0] <= pair[1]));
}
