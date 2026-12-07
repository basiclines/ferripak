use starfall_bastion::fx_audio::camera::{CameraMode, CameraRig};
use starfall_bastion::fx_audio::synth::{FxAudio, MAX_QUEUED_CUES, SoundCue, cue_for};
use starfall_bastion::gameplay::entities::{Enemy, EnemyKind};
use starfall_bastion::gameplay::{GameEvent, GameEventKind as Kind, GameSnapshot};

fn event(kind: Kind, value: u32) -> GameEvent {
    GameEvent {
        kind,
        value,
        ..GameEvent::default()
    }
}

fn cue_events(cues: impl Iterator<Item = SoundCue>) -> Vec<SoundCue> {
    cues.collect()
}

#[test]
fn all_audio_events_have_bounded_deterministic_descriptors() {
    let cases = [
        (Kind::Started, 0),
        (Kind::WaveStarted, 1),
        (Kind::LeaderEntered, 1),
        (Kind::Paused, 0),
        (Kind::Resumed, 0),
        (Kind::ShotFired, 0),
        (Kind::EnemyHit, 1),
        (Kind::EnemyKilled, 20),
        (Kind::MatchingAbsorption, 12),
        (Kind::ShieldDamaged, 4),
        (Kind::ShieldBroken, 4),
        (Kind::PhaseChanged, 0),
        (Kind::PhaseChanged, 1),
        (Kind::BeamFired, 0),
        (Kind::BeamKilled, 12),
        (Kind::DiveTelegraph, 2),
        (Kind::WaveCleared, 1),
        (Kind::StageCleared, 1),
        (Kind::Damaged, 2),
        (Kind::GameOver, 0),
    ];
    for (kind, value) in cases {
        let actual = cue_for(event(kind, value)).unwrap();
        let repeated = cue_for(event(kind, value)).unwrap();
        assert_eq!(actual, repeated, "{kind:?} must map deterministically");
        assert!(actual.seconds > 0.0 && actual.seconds <= 0.32);
        assert!(actual.gain > 0.0 && actual.gain <= 0.1);
        assert!((0.0..=2_000.0).contains(&actual.from_hz));
        assert!((0.0..=2_000.0).contains(&actual.to_hz));
    }
    assert_eq!(cue_for(event(Kind::TickAdvanced, 0)), None);
}

#[test]
fn queue_coalesces_shots_and_rate_limits_repeated_shield_impacts() {
    let mut fx = FxAudio::new();
    let shots = [event(Kind::ShotFired, 0); 4];
    fx.queue_events(&shots, false);
    assert_eq!(cue_events(fx.queued_cues()).len(), 1);

    let impact = [event(Kind::ShieldDamaged, 4)];
    fx.queue_events(&impact, false);
    let first_count = cue_events(fx.queued_cues()).len();
    fx.queue_events(&impact, false);
    fx.queue_events(&impact, false);
    assert_eq!(cue_events(fx.queued_cues()).len(), first_count);
    fx.queue_events(&impact, false);
    assert_eq!(cue_events(fx.queued_cues()).len(), first_count + 2);
}

#[test]
fn full_cue_queue_stays_bounded_and_keeps_higher_priority_feedback() {
    let mut fx = FxAudio::new();
    let menu_events = [event(Kind::Started, 0); MAX_QUEUED_CUES + 4];
    fx.queue_events(&menu_events, false);
    assert_eq!(cue_events(fx.queued_cues()).len(), MAX_QUEUED_CUES);

    fx.queue_events(&[event(Kind::Damaged, 2)], false);
    let cues = cue_events(fx.queued_cues());
    assert_eq!(cues.len(), MAX_QUEUED_CUES);
    assert!(
        cues.iter()
            .any(|cue| cue.from_hz == 260.0 && cue.gain == 0.09)
    );
}

#[test]
fn clear_stinger_is_staggered_and_beam_keeps_its_noise_transient() {
    let mut fx = FxAudio::new();
    fx.queue_events(&[event(Kind::WaveCleared, 0)], false);
    let notes = cue_events(fx.queued_cues());
    assert_eq!(notes.len(), 4);
    assert_eq!(
        notes.iter().map(|note| note.from_hz).collect::<Vec<_>>(),
        [523.0, 659.0, 784.0, 1047.0]
    );

    let mut beam = FxAudio::new();
    beam.queue_events(&[event(Kind::BeamFired, 0)], false);
    let sounds = cue_events(beam.queued_cues());
    assert_eq!(sounds.len(), 2);
    assert!(sounds.iter().any(|sound| sound.gain == 0.10));
    assert!(
        sounds
            .iter()
            .any(|sound| sound.wave == ferripak::audio::Wave::Noise)
    );
}

#[test]
fn shield_break_is_not_coalesced_away_after_a_normal_same_frame_impact() {
    let mut fx = FxAudio::new();
    fx.queue_events(
        &[event(Kind::ShieldDamaged, 2), event(Kind::ShieldBroken, 3)],
        false,
    );
    let sounds = cue_events(fx.queued_cues());
    assert!(
        sounds
            .iter()
            .any(|sound| { sound.wave == ferripak::audio::Wave::Noise && sound.seconds == 0.035 })
    );
    assert!(
        sounds
            .iter()
            .any(|sound| { sound.wave == ferripak::audio::Wave::Noise && sound.seconds == 0.055 })
    );
}

#[test]
fn snapshot_context_adds_bulwark_leader_and_combo_cues() {
    let mut previous = GameSnapshot::default();
    previous.entities.enemies[0] = Enemy {
        active: true,
        kind: EnemyKind::Bulwark,
        hit_points: 1,
        ..Enemy::default()
    };
    previous.entities.enemies[1] = Enemy {
        active: true,
        kind: EnemyKind::Leader,
        hit_points: 2,
        ..Enemy::default()
    };
    previous.combat.combo_multiplier = 3;
    let mut current = previous;
    current.entities.enemies[0] = Enemy::default();
    current.entities.enemies[1].hit_points = 1;
    current.combat.combo_multiplier = 4;

    let mut fx = FxAudio::new();
    fx.queue_frame_events(
        &[event(Kind::EnemyHit, 1), event(Kind::EnemyKilled, 20)],
        false,
        Some((&previous, &current)),
    );
    let sounds = cue_events(fx.queued_cues());
    assert!(sounds.iter().any(|sound| {
        sound.wave == ferripak::audio::Wave::Noise && sound.seconds == 0.025 && sound.gain == 0.025
    }));
    assert!(
        sounds.iter().any(|sound| {
            sound.from_hz == 330.0 && sound.to_hz == 330.0 && sound.seconds == 0.05
        })
    );
    assert!(sounds.iter().any(|sound| sound.from_hz == 660.0));
    assert!(sounds.iter().any(|sound| sound.from_hz == 784.0));
    assert!(sounds.iter().any(|sound| sound.from_hz == 988.0));
}

#[test]
fn leader_break_and_charge_milestone_add_distinct_stingers() {
    let mut previous = GameSnapshot::default();
    previous.entities.enemies[0] = Enemy {
        active: true,
        kind: EnemyKind::Leader,
        hit_points: 1,
        ..Enemy::default()
    };
    previous.player.beam_charge = 20;
    let mut current = previous;
    current.entities.enemies[0] = Enemy::default();
    current.player.beam_charge = 32;

    let mut fx = FxAudio::new();
    fx.queue_frame_events(
        &[
            event(Kind::EnemyHit, 0),
            event(Kind::EnemyKilled, 100),
            event(Kind::MatchingAbsorption, 12),
        ],
        false,
        Some((&previous, &current)),
    );
    let sounds = cue_events(fx.queued_cues());
    assert!(
        sounds
            .iter()
            .any(|sound| sound.from_hz == 660.0 && sound.to_hz == 990.0)
    );
    assert!(sounds.iter().any(|sound| sound.from_hz == 523.0));
    assert!(sounds.iter().any(|sound| sound.from_hz == 659.0));
    assert!(sounds.iter().any(|sound| sound.from_hz == 784.0));
}

#[test]
fn camera_modes_cycle_and_dynamic_follow_is_smooth_and_bounded() {
    let mut snapshot = GameSnapshot::default();
    snapshot.player.interceptor_x_q16 = 7 * 65_536;
    let mut rig = CameraRig::new(&snapshot);
    assert_eq!(rig.mode(), CameraMode::ArcadeTrench);
    assert_eq!(rig.cycle_mode(), CameraMode::DynamicChase);

    let first = rig.update(&snapshot, &[], false, false);
    let second = rig.update(&snapshot, &[], false, false);
    assert!(first.position[0] > 0.0 && first.position[0] < 0.5);
    assert!(second.position[0] > first.position[0]);
    assert!(second.position[0] <= 0.5);
    assert_eq!(rig.cycle_mode(), CameraMode::Cockpit);
    assert_eq!(rig.cycle_mode(), CameraMode::ArcadeTrench);
}

#[test]
fn camera_shake_is_deterministic_suppressed_and_resettable() {
    let snapshot = GameSnapshot::default();
    let damage = [event(Kind::Damaged, 2)];
    let mut left = CameraRig::new(&snapshot);
    let mut right = CameraRig::new(&snapshot);
    assert_eq!(
        left.update(&snapshot, &damage, false, false),
        right.update(&snapshot, &damage, false, false)
    );

    let mut reduced = CameraRig::new(&snapshot);
    let mut plain = CameraRig::new(&snapshot);
    assert_eq!(
        reduced.update(&snapshot, &damage, false, true),
        plain.update(&snapshot, &[], false, false)
    );
    reduced.set_mode(CameraMode::Cockpit);
    reduced.update(&snapshot, &damage, false, false);
    assert_eq!(reduced.pose().position[0], plain.pose().position[0]);

    left.set_mode(CameraMode::DynamicChase);
    left.update(&snapshot, &damage, false, false);
    left.reset(&snapshot);
    assert_eq!(left.mode(), CameraMode::ArcadeTrench);
    assert_eq!(left.pose(), CameraRig::new(&snapshot).pose());
}

#[test]
fn stage_clear_triggers_a_bounded_camera_sweep() {
    let snapshot = GameSnapshot::default();
    let mut rig = CameraRig::new(&snapshot);
    let stage_clear = [event(Kind::StageCleared, 1)];
    let initial = rig.update(&snapshot, &stage_clear, true, false);
    let next = rig.update(&snapshot, &[], false, false);
    assert_eq!(rig.mode(), CameraMode::DynamicChase);
    assert!(initial.target[0].abs() <= 0.9);
    assert!(next.target[0].abs() <= 0.9);
}
