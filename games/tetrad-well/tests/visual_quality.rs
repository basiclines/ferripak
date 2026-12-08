use ferripak::Quality;
use tetrad_well::visuals::{FxQuality, toggle_on_press};

#[test]
fn all_four_presets_have_distinct_labels_and_cycle_in_order() {
    let qualities = FxQuality::ALL;
    let labels: Vec<_> = qualities.into_iter().map(FxQuality::label).collect();

    assert_eq!(labels, ["FX LOW", "FX MEDIUM", "FX HIGH", "FX ULTRA"]);
    assert_eq!(
        qualities.map(FxQuality::uses_post_processing),
        [false, true, true, true]
    );
    for pair in qualities.windows(2) {
        assert_eq!(pair[0].next(), pair[1]);
    }
    assert_eq!(qualities[3].next(), qualities[0]);
}

#[test]
fn each_preset_selects_a_distinct_bloom_and_reflection_profile() {
    let qualities = FxQuality::ALL;

    assert_eq!(qualities.map(FxQuality::bloom_strength), [0, 210, 142, 112]);
    assert_eq!(
        qualities.map(FxQuality::bloom_threshold),
        [1.0, 0.42, 0.62, 0.68]
    );
    assert_eq!(
        qualities.map(FxQuality::uses_reflection),
        [false, false, true, true]
    );
    assert_eq!(
        qualities.map(FxQuality::uses_showcase_meshes),
        [false, false, false, true]
    );
    assert!(FxQuality::Medium.bloom_threshold() < FxQuality::High.bloom_threshold());
    assert!(FxQuality::Medium.bloom_strength() > FxQuality::High.bloom_strength());
}

#[test]
fn core_quality_maps_to_the_matching_visual_preset() {
    assert_eq!(FxQuality::from_core(Quality::Low), FxQuality::Low);
    assert_eq!(FxQuality::from_core(Quality::Medium), FxQuality::Medium);
    assert_eq!(FxQuality::from_core(Quality::High), FxQuality::High);
    assert_eq!(FxQuality::from_core(Quality::Ultra), FxQuality::Ultra);
}

#[test]
fn reduced_motion_toggle_is_edge_triggered() {
    let enabled = toggle_on_press(false, true, false);
    assert!(enabled);
    assert!(toggle_on_press(enabled, true, true));

    let released = toggle_on_press(enabled, false, true);
    assert!(released);
    assert!(!toggle_on_press(released, true, false));
}

#[test]
fn particle_budget_scales_with_each_visual_preset() {
    let budgets: Vec<_> = FxQuality::ALL
        .into_iter()
        .map(FxQuality::particle_budget)
        .collect();
    assert_eq!(budgets, [12, 36, 64, 96]);
}

#[test]
fn each_preset_selects_its_distinct_render_profile() {
    let profiles = FxQuality::ALL.map(FxQuality::profile);

    assert_eq!(
        profiles.map(|profile| profile.bloom_divisor),
        [None, Some(4), Some(2), Some(2)]
    );
    assert_eq!(
        profiles.map(|profile| profile.reflection_strength),
        [0.0, 0.0, 0.96, 0.99]
    );
    assert_eq!(
        profiles.map(|profile| profile.floor_alpha),
        [255, 255, 196, 196]
    );
    assert_eq!(
        profiles.map(|profile| profile.detailed_geometry),
        [false, false, false, true]
    );
}
