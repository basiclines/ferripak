use glimmer_circuit::gameplay::save::{SAVE_SIZE, SaveError, decode_payload, encode_payload};

#[test]
fn fixed_save_envelope_round_trips_payload_and_rejects_corruption() {
    let mut payload = [0; 128];
    payload[0..4].copy_from_slice(&0x474c_4301_u32.to_le_bytes());
    payload[32..36].copy_from_slice(&1_800_u32.to_le_bytes());

    let encoded = encode_payload(&payload);
    assert_eq!(encoded.len(), SAVE_SIZE);
    assert_eq!(&encoded[..4], b"GLC1");
    assert_eq!(decode_payload(&encoded), Ok(payload));

    let mut corrupted = encoded;
    corrupted[24] ^= 0x80;
    assert_eq!(decode_payload(&corrupted), Err(SaveError::InvalidChecksum));
}
