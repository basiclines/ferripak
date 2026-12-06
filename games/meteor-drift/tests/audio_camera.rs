use ferripak::audio::{Sound, Wave};
use meteor_drift::{
    fx_audio::{
        camera::{self, CameraMode},
        synth::{self, Cue, FxAudio},
    },
    gameplay::{GameEvent, GameEvents, GameMode, GameSnapshot, GameState},
};

fn snapshot(event: Option<GameEvent>, tick: u64) -> GameSnapshot {
    let mut state = GameState::default();
    state.mode = GameMode::Playing;
    state.tick = tick;
    let mut events = GameEvents::default();
    if let Some(event) = event {
        events.push(event);
    }
    GameSnapshot::from_state(&state, events)
}

fn frequency(sound: Sound) -> f32 {
    sound.from_hz
}

#[test]
fn each_game_event_has_a_deterministic_cue() {
    let mappings = [
        (GameEvent::Menu, Cue::Menu),
        (GameEvent::Thrust, Cue::Thrust),
        (GameEvent::PulseFired, Cue::Pulse),
        (GameEvent::MeteorHit, Cue::Impact),
        (GameEvent::CoreReveal, Cue::Core),
        (GameEvent::GravityBurst, Cue::Burst),
        (GameEvent::BoundaryWarning, Cue::Warning),
        (GameEvent::WaveClear, Cue::Clear),
        (GameEvent::ShipLoss, Cue::Loss),
        (GameEvent::QualityChanged, Cue::Quality),
    ];
    for (event, expected) in mappings {
        assert_eq!(synth::cue_for(event), expected);
    }
}

#[test]
fn event_plans_stay_audible_bounded_and_repeatable() {
    let events = [
        GameEvent::Menu,
        GameEvent::Thrust,
        GameEvent::PulseFired,
        GameEvent::MeteorHit,
        GameEvent::CoreReveal,
        GameEvent::GravityBurst,
        GameEvent::BoundaryWarning,
        GameEvent::WaveClear,
        GameEvent::ShipLoss,
        GameEvent::QualityChanged,
    ];
    let mut first = FxAudio::default();
    let mut second = FxAudio::default();
    for (tick, event) in events.into_iter().enumerate() {
        let frame = snapshot(Some(event), tick as u64);
        let plan = first.update(&frame);
        assert_eq!(plan, second.update(&frame));
        assert!(plan.len <= 2);
        assert!(plan.active_voices <= 8);
        for sound in plan.sounds.into_iter().flatten() {
            assert!(sound.seconds > 0.0 && sound.seconds <= 0.20);
            assert!(sound.volume > 0.0 && sound.volume <= 0.12);
            if sound.wave == Wave::Sine {
                assert!(sound.from_hz > 0.0 && sound.to_hz > 0.0);
            }
        }
    }
}

#[test]
fn thrust_retriggers_no_more_than_once_every_four_ticks() {
    let mut audio = FxAudio::default();
    let plans: Vec<_> = (0..5)
        .map(|tick| audio.update(&snapshot(Some(GameEvent::Thrust), tick)))
        .collect();
    assert_eq!(
        plans.iter().map(|plan| plan.len).collect::<Vec<_>>(),
        [1, 0, 0, 0, 1]
    );
    assert!(plans[0].sounds[0].unwrap().volume > 0.0);
}

#[test]
fn reaching_the_fourth_combo_level_plays_a_three_note_escalation() {
    let mut audio = FxAudio::default();
    let mut hit = snapshot(Some(GameEvent::MeteorHit), 0);
    hit.combo = 4;
    let first = audio.update(&hit);
    let second = audio.update(&snapshot(None, 1));
    let third = audio.update(&snapshot(None, 2));
    assert_eq!(
        [
            first.sounds[0].unwrap().from_hz,
            second.sounds[0].unwrap().from_hz,
            third.sounds[0].unwrap().from_hz,
        ],
        [523.0, 659.0, 784.0]
    );
    assert_eq!(audio.update(&snapshot(None, 3)).len, 0);
}

#[test]
fn pause_uses_a_descending_menu_sweep() {
    let mut audio = FxAudio::default();
    let mut paused = snapshot(Some(GameEvent::Menu), 0);
    paused.mode = GameMode::Paused;
    let plan = audio.update(&paused);
    let sound = plan.sounds[0].unwrap();
    assert_eq!((sound.from_hz, sound.to_hz), (440.0, 330.0));
}

#[test]
fn wave_clear_plays_an_ascending_four_note_stinger() {
    let mut audio = FxAudio::default();
    let mut notes = Vec::new();
    for tick in 0..4 {
        let event = (tick == 0).then_some(GameEvent::WaveClear);
        let plan = audio.update(&snapshot(event, tick));
        assert_eq!(plan.len, 1);
        notes.push(frequency(plan.sounds[0].unwrap()));
    }
    assert_eq!(notes, [440.0, 554.0, 659.0, 880.0]);
}

#[test]
fn game_over_follows_the_loss_sweep_with_a_quiet_low_note() {
    let mut audio = FxAudio::default();
    let mut loss = snapshot(Some(GameEvent::ShipLoss), 0);
    loss.mode = GameMode::GameOver;
    let first = audio.update(&loss);
    let next = audio.update(&snapshot(None, 1));
    assert_eq!(first.len, 1);
    assert_eq!(first.sounds[0].unwrap().from_hz, 300.0);
    assert_eq!(next.len, 1);
    assert_eq!(next.sounds[0].unwrap().from_hz, 110.0);
    assert!(next.sounds[0].unwrap().volume < 0.05);
}

#[test]
fn core_camera_option_overrides_the_game_selected_mode() {
    assert_eq!(
        camera::effective_mode(
            CameraMode::ArcadeOverhead,
            Some(ferripak::CameraMode::Chase)
        ),
        CameraMode::DynamicChase
    );
    assert_eq!(
        camera::effective_mode(CameraMode::DynamicChase, Some(ferripak::CameraMode::Wide)),
        CameraMode::ArcadeOverhead
    );
    assert_eq!(
        camera::effective_mode(CameraMode::DynamicChase, None),
        CameraMode::DynamicChase
    );
}

#[test]
fn camera_controls_toggle_modes_and_reduced_motion_state() {
    let mut settings = camera::CameraSettings::default();
    assert_eq!(settings.selected_mode(), CameraMode::ArcadeOverhead);
    assert!(!settings.reduced_motion());

    settings.toggle_mode();
    settings.toggle_reduced_motion();
    assert_eq!(settings.selected_mode(), CameraMode::DynamicChase);
    assert!(settings.reduced_motion());

    settings.toggle_mode();
    settings.toggle_reduced_motion();
    assert_eq!(settings.selected_mode(), CameraMode::ArcadeOverhead);
    assert!(!settings.reduced_motion());
}

#[test]
fn chase_plan_banks_and_looks_ahead_without_leaving_its_bounds() {
    let mut state = GameState::default();
    state.mode = GameMode::Playing;
    state.skiff.vx = 65_536;
    state.skiff.vy = 65_536;
    let view = GameSnapshot::from_state(&state, GameEvents::default());
    let plan = camera::plan(CameraMode::DynamicChase, &view, false, None, 0);
    let ahead = (plan.look_ahead.0 as f32).hypot(plan.look_ahead.1 as f32) / 65_536.0;
    assert!(plan.perspective);
    assert!(ahead <= 1.5);
    assert!(plan.bank.abs() <= 0.08);

    let reduced = camera::plan(CameraMode::DynamicChase, &view, true, None, 0);
    assert_eq!(reduced.bank, 0.0);
    assert_eq!(reduced.look_ahead, plan.look_ahead);
}

#[test]
fn non_playing_modes_return_to_overhead_and_stage_sweep_respects_reduced_motion() {
    let mut state = GameState::default();
    state.mode = GameMode::Paused;
    let paused = GameSnapshot::from_state(&state, GameEvents::default());
    assert!(!camera::plan(CameraMode::DynamicChase, &paused, false, None, 0).perspective);

    state.mode = GameMode::StageClear;
    state.arena.wave_tick = 45;
    let clear = GameSnapshot::from_state(&state, GameEvents::default());
    assert!(camera::plan(CameraMode::ArcadeOverhead, &clear, false, None, 0).stage_sweep > 1.9);
    assert_eq!(
        camera::plan(CameraMode::ArcadeOverhead, &clear, true, None, 0).stage_sweep,
        0.0
    );
}

#[test]
fn impact_shake_is_deterministic_bounded_and_decays() {
    let mut frame = snapshot(Some(GameEvent::MeteorHit), 12);
    let start = camera::plan(CameraMode::ArcadeOverhead, &frame, false, Some(0), 12);
    let repeat = camera::plan(CameraMode::ArcadeOverhead, &frame, false, Some(0), 12);
    let settled = camera::plan(CameraMode::ArcadeOverhead, &frame, false, Some(12), 12);
    assert_eq!(start.shake, repeat.shake);
    assert!(start.shake.0.abs() <= 0.16 && start.shake.1.abs() <= 0.16);
    assert_eq!(settled.shake, (0.0, 0.0));
    frame.events = GameEvents::default();
    assert_eq!(
        camera::plan(CameraMode::ArcadeOverhead, &frame, true, Some(0), 12).shake,
        (0.0, 0.0)
    );
}
