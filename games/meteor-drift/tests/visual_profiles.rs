use meteor_drift::visuals::{
    meshes::{self, MeteorSize},
    postfx::{self, QualityTier},
};
use meteor_drift::{
    gameplay::{GameEvents, GameMode, GameSnapshot, GameState},
    visuals::scene,
};

#[test]
fn each_quality_tier_adds_a_distinct_presentation_step() {
    let tiers = [
        QualityTier::Low,
        QualityTier::Medium,
        QualityTier::High,
        QualityTier::Ultra,
    ];
    let plans = tiers.map(postfx::plan);

    assert_eq!(plans[0].bloom_divisor, None);
    assert_eq!(plans[1].bloom_divisor, Some(4));
    assert_eq!(plans[2].bloom_divisor, Some(2));
    assert!(plans[2].reflection);
    assert!(plans[3].soft_shadows && plans[3].lens_glow);
    assert_eq!(plans.map(|plan| plan.dynamic_lights), [0, 1, 4, 4]);
}

#[test]
fn mesh_detail_and_fracture_progress_with_quality() {
    let profiles = [
        QualityTier::Low,
        QualityTier::Medium,
        QualityTier::High,
        QualityTier::Ultra,
    ]
    .map(|tier| meshes::profile(MeteorSize::Large, tier));

    assert_eq!(profiles.map(|profile| profile.subdivisions), [3, 4, 5, 6]);
    assert!(!profiles[0].fractured && !profiles[1].fractured);
    assert!(profiles[2].fractured && profiles[3].fractured);
    assert_eq!(profiles.map(|profile| profile.seam_bands), [0, 0, 2, 4]);
}

#[test]
fn generated_meteor_geometry_stays_within_each_tier_face_budget() {
    let tiers = [
        (QualityTier::Low, 8, 12),
        (QualityTier::Medium, 20, 32),
        (QualityTier::High, 40, 64),
        (QualityTier::Ultra, 64, 96),
    ];
    for (tier, minimum, maximum) in tiers {
        for size in [MeteorSize::Large, MeteorSize::Medium, MeteorSize::Small] {
            let profile = meshes::profile(size, tier);
            let geometry = meshes::geometry(profile, tier);
            assert_eq!(
                geometry.triangle_count(),
                meshes::triangle_count(profile, tier)
            );
            assert!((minimum..=maximum).contains(&geometry.triangle_count()));
            assert_eq!(geometry.normals.len(), geometry.positions.len());
            assert_eq!(geometry.texcoords.len(), geometry.triangle_count() * 6);
        }
    }
}

#[test]
fn each_tier_and_size_has_a_distinct_cached_mesh() {
    let tiers = [
        QualityTier::Low,
        QualityTier::Medium,
        QualityTier::High,
        QualityTier::Ultra,
    ];
    let mut indices = Vec::new();
    for tier in tiers {
        for size in [MeteorSize::Large, MeteorSize::Medium, MeteorSize::Small] {
            let profile = meshes::profile(size, tier);
            indices.push(meshes::cache_index(profile, tier));
        }
    }

    indices.sort_unstable();
    indices.dedup();
    assert_eq!(indices.len(), 12);
}

#[test]
fn fractured_profile_deforms_the_generated_mesh() {
    let profile = meshes::profile(MeteorSize::Large, QualityTier::High);
    let fractured = meshes::geometry(profile, QualityTier::High);
    let smooth = meshes::geometry(
        meshes::MeshProfile {
            fractured: false,
            ..profile
        },
        QualityTier::High,
    );

    assert_ne!(fractured.positions, smooth.positions);
    assert_eq!(fractured.triangle_count(), smooth.triangle_count());
}

#[test]
fn ultra_camera_interpolation_stops_during_the_final_90_wave_ticks() {
    assert!(scene::camera_interpolation_enabled(
        QualityTier::Ultra,
        GameMode::Playing,
        3_509,
    ));
    assert!(!scene::camera_interpolation_enabled(
        QualityTier::Ultra,
        GameMode::Playing,
        3_510,
    ));
    assert!(scene::camera_interpolation_enabled(
        QualityTier::High,
        GameMode::Playing,
        3_510,
    ));
    assert!(!scene::camera_interpolation_enabled(
        QualityTier::Ultra,
        GameMode::StageClear,
        0,
    ));

    let mut state = GameState::default();
    state.mode = GameMode::Playing;
    state.arena.wave_tick = 3_510;
    let snapshot = GameSnapshot::from_state(&state, GameEvents::default());
    assert!(!scene::camera_interpolation_enabled(
        QualityTier::Ultra,
        snapshot.mode,
        snapshot.wave_tick,
    ));
}
