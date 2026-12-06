use meteor_drift::gameplay::{GameMode, GameState, save};

#[test]
fn save_roundtrip_preserves_scaffold_state_and_rejects_bad_checksum() {
    let mut state = GameState::default();
    state.tick = 1_234;
    state.mode = GameMode::Playing;
    state.score = 987;
    state.combat.combo = 3;
    state.combat.combo_timer = 45;
    state.combat.fire_cooldown = 6;
    state.combat.burst_cooldown = 12;
    state.combat.burst_charge = 80;
    state.arena.wave_tick = 2_345;
    state.arena.radius = 17 << 16;
    state.arena.shrink_rate = 73;
    state.skiff.x = -12_345;
    state.skiff.heading = 42_000;

    let encoded = save::encode(&state);
    assert_eq!(encoded.len(), save::SAVE_SIZE);
    assert_eq!(&encoded[38..40], &3u16.to_le_bytes());
    assert_eq!(&encoded[40..42], &45u16.to_le_bytes());
    assert_eq!(&encoded[48..52], &2_345u32.to_le_bytes());
    assert_eq!(&encoded[52..56], &(17i32 << 16).to_le_bytes());
    assert_eq!(&encoded[56..60], &73i32.to_le_bytes());
    assert_eq!(save::decode(&encoded), Some(state));

    let mut damaged = encoded;
    damaged[save::SAVE_SIZE - 1] = 1;
    assert_eq!(save::decode(&damaged), None);
}
