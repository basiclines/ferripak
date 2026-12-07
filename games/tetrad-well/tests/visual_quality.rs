use ferripak::Quality;
use tetrad_well::visuals::FxQuality;

#[test]
fn all_four_presets_have_distinct_labels_and_cycle_in_order() {
    let qualities = FxQuality::ALL;
    let labels: Vec<_> = qualities.into_iter().map(FxQuality::label).collect();

    assert_eq!(labels, ["FX LOW", "FX MEDIUM", "FX HIGH", "FX ULTRA"]);
    for pair in qualities.windows(2) {
        assert_eq!(pair[0].next(), pair[1]);
    }
    assert_eq!(qualities[3].next(), qualities[0]);
}

#[test]
fn core_quality_maps_to_the_matching_visual_preset() {
    assert_eq!(FxQuality::from_core(Quality::Low), FxQuality::Low);
    assert_eq!(FxQuality::from_core(Quality::Medium), FxQuality::Medium);
    assert_eq!(FxQuality::from_core(Quality::High), FxQuality::High);
    assert_eq!(FxQuality::from_core(Quality::Ultra), FxQuality::Ultra);
}
