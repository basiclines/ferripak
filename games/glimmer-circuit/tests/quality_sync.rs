use glimmer_circuit::visuals::{self, QualityTier};

#[test]
fn select_cycles_on_edges_and_core_override_resynchronizes() {
    let mappings = [
        (ferripak::Quality::Low, QualityTier::Low),
        (ferripak::Quality::Medium, QualityTier::Medium),
        (ferripak::Quality::High, QualityTier::High),
        (ferripak::Quality::Ultra, QualityTier::Ultra),
    ];
    for (core, tier) in mappings {
        assert_eq!(QualityTier::from_core_quality(core), tier);
    }

    let tiers = [
        QualityTier::Low,
        QualityTier::Medium,
        QualityTier::High,
        QualityTier::Ultra,
    ];
    for (index, tier) in tiers.iter().enumerate() {
        assert_eq!(tier.next(), tiers[(index + 1) % tiers.len()]);
        assert_eq!(
            visuals::synchronize_quality_tier(*tier, true, None),
            tiers[(index + 1) % tiers.len()]
        );
        assert_eq!(
            visuals::synchronize_quality_tier(*tier, false, Some(QualityTier::Low)),
            QualityTier::Low
        );
    }
    assert_eq!(
        visuals::synchronize_quality_tier(QualityTier::Medium, false, None),
        QualityTier::Medium
    );
}

#[test]
fn hud_quality_labels_and_postfx_plans_match_each_tier() {
    let cases = [
        (QualityTier::Low, "Low", false, false, 0),
        (QualityTier::Medium, "Medium", true, false, 2),
        (QualityTier::High, "High", true, true, 4),
        (QualityTier::Ultra, "Ultra", true, true, 4),
    ];
    for (tier, label, bloom, reflection, point_lights) in cases {
        let plan = visuals::postfx::plan_for(tier);
        assert_eq!(tier.label(), label);
        assert_eq!(plan.bloom, bloom);
        assert_eq!(plan.reflection, reflection);
        assert_eq!(plan.soft_contact_shadows, tier == QualityTier::Ultra);
        assert_eq!(plan.point_lights, point_lights);
    }
}

#[test]
fn shader_sources_match_their_graphics_api_versions() {
    let gles2 = visuals::shaders::lit_sources(visuals::shaders::ShaderVariant::Gles2);
    let vertex = gles2.vertex.to_str().unwrap();
    let fragment = gles2.fragment.to_str().unwrap();
    assert!(vertex.starts_with("#version 100"));
    assert!(vertex.contains("attribute") && vertex.contains("varying"));
    assert!(fragment.contains("precision mediump float"));
    assert!(fragment.contains("gl_FragColor"));
    assert!(fragment.contains("0.48 + 0.82 * diffuse"));
    assert!(fragment.contains("pointPosition3") && fragment.contains("pointCount"));

    let gl33 = visuals::shaders::lit_sources(visuals::shaders::ShaderVariant::Gl33);
    assert!(
        gl33.vertex
            .to_str()
            .unwrap()
            .starts_with("#version 330 core")
    );
    let fragment = gl33.fragment.to_str().unwrap();
    assert!(fragment.contains("out vec4 finalColor"));
    assert!(fragment.contains("0.48 + 0.82 * diffuse"));
    assert!(fragment.contains("pointPosition3") && fragment.contains("pointCount"));
    assert!(
        visuals::shaders::POST_FRAGMENT_GL33
            .to_str()
            .unwrap()
            .contains("texture(")
    );
}
