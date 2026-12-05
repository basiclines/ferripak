use hopper_crossing::gameplay::save::{SAVE_SIZE, SaveError, SaveRecord};

#[test]
fn persistent_record_round_trips_in_the_researched_envelope() {
    let record = SaveRecord {
        score: 12_345,
        best_score: 67_890,
        wave: 4,
    };
    let bytes = record.encode();

    assert_eq!(bytes.len(), SAVE_SIZE);
    assert_eq!(SaveRecord::decode(&bytes), Ok(record));

    let mut malformed = bytes;
    malformed[16] ^= 1;
    assert_eq!(
        SaveRecord::decode(&malformed),
        Err(SaveError::InvalidChecksum)
    );
}
