use meteor_drift::visuals::{
    meshes::{self, MeteorSize},
    postfx::{self, QualityTier},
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
