use starfall_bastion::gameplay::{GameSnapshot, GameState, Polarity, save};

#[test]
fn fixed_size_save_roundtrips_domain_snapshot() {
    let snapshot = GameSnapshot {
        state: GameState::Playing,
        tick: 42,
        interceptor_x_q16: -65_536,
        interceptor_velocity_q16: 16_384,
        score: 120,
        best_score: 300,
        lives: 2,
        polarity: Polarity::Void,
        beam_charge: 48,
    };

    let encoded = save::encode(&snapshot);

    assert_eq!(encoded.len(), save::SAVE_STATE_SIZE);
    assert_eq!(save::decode(&encoded), Ok(snapshot));
}

#[test]
fn save_rejects_a_corrupted_payload() {
    let mut encoded = save::encode(&GameSnapshot::default());
    encoded[30] ^= 1;

    assert_eq!(
        save::decode(&encoded),
        Err(save::SaveError::InvalidChecksum)
    );
}
