use tetrad_well::gameplay::*;

#[test]
fn save_state_round_trips() {
    let save = save::SaveState {
        frame: 1_234,
        score: 56_789,
        stage: 3,
    };

    assert_eq!(save::SaveState::decode(&save.encode()), Ok(save));
}

#[test]
fn save_state_rejects_truncated_input() {
    assert_eq!(
        save::SaveState::decode(&[0; 4]),
        Err(save::SaveError::InvalidLength)
    );
}

#[test]
fn save_state_rejects_unknown_versions() {
    let mut bytes = save::SaveState::default().encode();
    bytes[4] = 1;

    assert_eq!(
        save::SaveState::decode(&bytes),
        Err(save::SaveError::UnsupportedVersion)
    );
}
