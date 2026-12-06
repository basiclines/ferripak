use hopper_crossing::{
    gameplay::{GameMode, GameState, stages},
    visuals::{
        QualityTier,
        meshes::GeometryStyle,
        postfx::{EffectCapabilities, plan},
        scene::{
            CourierPose, LaneKind, MovingMesh, SceneryKind, build_frame,
            build_frame_with_capabilities, ultra_camera_offset,
        },
        shaders::{
            BLUR_FRAGMENT_GLES2, BRIGHT_FRAGMENT_GLES2, FRAGMENT_GLES2, GRADE_FRAGMENT_GLES2,
            SOFT_SHADOW_FRAGMENT_GLES2, ULTRA_FRAGMENT_GLES2, VERTEX_GLES2, WATER_FRAGMENT_GLES2,
        },
    },
};

fn snapshot() -> hopper_crossing::gameplay::GameSnapshot {
    GameState::with_seed(0x4843_5033, GameMode::Playing).snapshot()
}

#[test]
fn shader_sources_use_the_gles2_glsl_es_100_surface() {
    let shaders = [
        VERTEX_GLES2,
        FRAGMENT_GLES2,
        ULTRA_FRAGMENT_GLES2,
        WATER_FRAGMENT_GLES2,
        SOFT_SHADOW_FRAGMENT_GLES2,
        GRADE_FRAGMENT_GLES2,
        BRIGHT_FRAGMENT_GLES2,
        BLUR_FRAGMENT_GLES2,
    ];

    for source in shaders {
        assert!(source.starts_with("\n#version 100"));
        assert!(!source.contains("#version 330"));
        assert!(!source.contains("layout("));
        assert!(!source.contains("texture("));
    }
    assert!(FRAGMENT_GLES2.contains("precision mediump float;"));
    assert!(WATER_FRAGMENT_GLES2.contains("texture2D("));
    assert!(WATER_FRAGMENT_GLES2.contains("reflectionTexture"));
    assert!(WATER_FRAGMENT_GLES2.contains("pow(1.0 - max(dot(n, v)"));
    assert!(SOFT_SHADOW_FRAGMENT_GLES2.contains("smoothstep"));
}

#[test]
fn ultra_lighting_keeps_a_bright_diffuse_floor_for_scene_readability() {
    let ultra = build_frame(&snapshot(), QualityTier::Ultra);

    assert!(ultra.lighting.ambient >= 0.4);
    assert!(ULTRA_FRAGMENT_GLES2.contains("uniform float ambient;"));
    assert!(
        ULTRA_FRAGMENT_GLES2.contains("base * (ambient + keyColor * diffuse * (1.0 - metalness))")
    );
}

#[test]
fn all_quality_tiers_have_distinct_scene_and_postfx_plans() {
    let snapshot = snapshot();
    let low = build_frame(&snapshot, QualityTier::Low);
    let medium = build_frame(&snapshot, QualityTier::Medium);
    let high = build_frame(&snapshot, QualityTier::High);
    let ultra = build_frame(&snapshot, QualityTier::Ultra);

    assert_eq!(low.tier, QualityTier::Low);
    assert_eq!(medium.tier, QualityTier::Medium);
    assert_eq!(high.tier, QualityTier::High);
    assert_eq!(ultra.tier, QualityTier::Ultra);
    assert!(!low.effects.bloom);
    assert_eq!(medium.effects.bloom_divisor, 4);
    assert!(!medium.effects.reflection);
    assert_eq!(high.effects.bloom_divisor, 2);
    assert!(high.effects.reflection);
    assert_eq!(ultra.meshes.courier_parts, 8);
    assert!(ultra.effects.soft_shadows);
    assert_eq!(low.meshes.courier_style, GeometryStyle::Faceted);
    assert_eq!(medium.meshes.courier_style, GeometryStyle::Beveled);
    assert_eq!(ultra.meshes.vehicle_style, GeometryStyle::Showcase);
    assert_ne!(low.meshes, medium.meshes);
    assert_ne!(medium.meshes, high.meshes);
    assert_ne!(high.meshes, ultra.meshes);
}

#[test]
fn missing_targets_fall_back_to_the_highest_supported_tier() {
    let capabilities = EffectCapabilities {
        quarter_bloom: true,
        half_bloom: false,
        reflection: false,
        ultra_showcase: false,
    };
    let frame = build_frame_with_capabilities(&snapshot(), QualityTier::Ultra, capabilities);

    assert_eq!(frame.requested_tier, QualityTier::Ultra);
    assert_eq!(frame.tier, QualityTier::Medium);
    assert_eq!(frame.hud.quality_badge, "FX MEDIUM");
    assert_eq!(plan(QualityTier::High, false).active, QualityTier::Low);

    let no_reflection = EffectCapabilities {
        quarter_bloom: true,
        half_bloom: true,
        reflection: false,
        ultra_showcase: true,
    };
    assert_eq!(
        build_frame_with_capabilities(&snapshot(), QualityTier::High, no_reflection).tier,
        QualityTier::Medium
    );
}

#[test]
fn ultra_camera_tracks_the_courier_within_whole_board_bounds() {
    assert_eq!(
        ultra_camera_offset(CourierPose {
            x: 10.0,
            z: 12.0,
            lift: 0.0,
            hopping: false,
        }),
        [0.55, 0.45]
    );
    assert_eq!(
        ultra_camera_offset(CourierPose {
            x: 0.0,
            z: 0.0,
            lift: 0.0,
            hopping: false,
        }),
        [-0.55, -0.45]
    );
}

#[test]
fn scene_contains_full_board_hazards_docks_and_readable_hud() {
    let state = GameState::with_seed(0x4843_5033, GameMode::Playing);
    let before = state.clone();
    let frame = build_frame(&state.snapshot(), QualityTier::High);

    assert_eq!(state, before);
    assert_eq!(frame.lanes.len(), 13);
    assert_eq!(frame.lanes[1].kind, LaneKind::Road);
    assert_eq!(frame.lanes[6].kind, LaneKind::Median);
    assert_eq!(frame.lanes[7].kind, LaneKind::River);
    assert_eq!(frame.lanes[12].kind, LaneKind::Destination);
    assert_eq!(frame.docks.iter().filter(|dock| dock.active).count(), 1);
    assert!((25..=45).contains(&frame.objects.len()));
    assert!(
        frame
            .objects
            .iter()
            .any(|object| { matches!(object.kind, MovingMesh::Hauler | MovingMesh::ServiceDrone) })
    );
    assert!(frame.objects.iter().any(|object| {
        matches!(
            object.kind,
            MovingMesh::MaintenanceSkiff | MovingMesh::IceRaft
        )
    }));
    assert_eq!(frame.hud.quality_badge, "FX HIGH");
    assert_eq!(frame.hud.lives, 3);
    assert_eq!(frame.scenery.len(), 5);
    assert!(
        frame
            .scenery
            .iter()
            .any(|prop| prop.kind == SceneryKind::FreightArch)
    );
}

#[test]
fn surge_scene_adds_icebreaker_and_warning_without_gameplay_writes() {
    let mut state = GameState::with_seed(0x4843_5033, GameMode::Playing);
    state.run.stage = 3;
    state.run.timer_ticks = 600;
    let before = state.clone();
    let frame = build_frame(&state.snapshot(), QualityTier::Ultra);

    assert_eq!(state, before);
    assert_eq!(
        frame.hud.warning,
        hopper_crossing::visuals::hud::HudWarning::Surge
    );
    assert!(
        frame
            .objects
            .iter()
            .any(|object| object.kind == MovingMesh::Icebreaker)
    );
    assert_eq!(frame.palette.beacon, [255, 142, 113]);
}

#[test]
fn rendered_traffic_and_hazards_match_gameplay_stage_rules() {
    for seed in [0x4843_5033, 0x1357_9bdf, 0xfedc_ba98] {
        for wave in [1, 2, 5] {
            for stage_number in [1, 3] {
                for tick in [0, 29, 30, 119, 120, 239, 600] {
                    let mut state = GameState::with_seed(seed, GameMode::Playing);
                    state.run.wave = wave;
                    state.run.stage = stage_number;
                    state.run.timer_ticks = if stage_number == 3 { 600 } else { 4_500 };
                    state.tick = tick;
                    let snapshot = state.snapshot();
                    let frame = build_frame(&snapshot, QualityTier::Low);

                    for lane in 0..5_u8 {
                        let road_row = lane + 1;
                        let vehicles: Vec<_> = frame
                            .objects
                            .iter()
                            .filter(|object| object.lane == road_row)
                            .collect();
                        assert_eq!(
                            vehicles.len(),
                            usize::from(stages::traffic_count(&state, lane))
                        );
                        for (slot, object) in vehicles.into_iter().enumerate() {
                            let slot = slot as u8;
                            assert_eq!(
                                (object.x * 256.0).round() as i32,
                                stages::traffic_x_q8(&state, lane, slot, tick)
                            );
                            assert_eq!(
                                (object.width * 256.0).round() as i32,
                                stages::vehicle_length_q8(lane, slot)
                            );
                        }

                        let river_row = lane + 7;
                        let carriers: Vec<_> = frame
                            .objects
                            .iter()
                            .filter(|object| {
                                object.lane == river_row && object.kind != MovingMesh::Icebreaker
                            })
                            .collect();
                        assert_eq!(
                            carriers.len(),
                            usize::from(stages::carrier_count(&state, lane))
                        );
                        for (slot, object) in carriers.into_iter().enumerate() {
                            let slot = slot as u8;
                            assert_eq!(
                                (object.x * 256.0).round() as i32,
                                stages::carrier_x_q8(&state, lane, slot, tick)
                            );
                            assert_eq!(
                                (object.width * 256.0).round() as i32,
                                stages::carrier_length_q8(&state, lane, slot)
                            );
                            assert_eq!(
                                object.submerged,
                                stages::lane_is_submerged(&state, lane, tick)
                            );
                            assert_eq!(
                                object.emissive,
                                stages::lane_is_telegraphing(&state, lane, tick)
                            );
                        }
                        assert_eq!(
                            frame.lanes[usize::from(river_row)].submerged,
                            stages::lane_is_submerged(&state, lane, tick)
                        );
                        assert_eq!(
                            frame.lanes[usize::from(river_row)].warning,
                            stages::lane_is_telegraphing(&state, lane, tick)
                        );
                    }

                    let icebreakers: Vec<_> = frame
                        .objects
                        .iter()
                        .filter(|object| object.kind == MovingMesh::Icebreaker)
                        .collect();
                    assert_eq!(icebreakers.len(), usize::from(stages::surge_active(&state)));
                    if let Some(icebreaker) = icebreakers.first() {
                        assert_eq!(
                            (icebreaker.x * 256.0).round() as i32,
                            stages::icebreaker_x_q8(&state)
                        );
                        assert_eq!(icebreaker.lane, stages::surge_lane(&state) + 7);
                    }
                }
            }
        }
    }
}
