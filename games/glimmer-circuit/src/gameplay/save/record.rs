use super::{RECORD_MAGIC, RECORD_SIZE, SaveError, decode_envelope, envelope, read_u32, write_u32};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersistentRecord {
    pub best_score: u32,
    pub furthest_stage: u8,
}

pub fn encode_record(record: PersistentRecord) -> [u8; RECORD_SIZE] {
    let mut payload = [0; 8];
    write_u32(&mut payload, 0, record.best_score);
    payload[4] = record.furthest_stage.max(1);
    envelope(RECORD_MAGIC, &payload)
}

pub fn decode_record(bytes: &[u8]) -> Result<PersistentRecord, SaveError> {
    let payload: [u8; 8] = decode_envelope(bytes, RECORD_MAGIC)?;
    if payload[4] == 0 || payload[5..].iter().any(|byte| *byte != 0) {
        return Err(SaveError::InvalidState);
    }
    Ok(PersistentRecord {
        best_score: read_u32(&payload, 0),
        furthest_stage: payload[4],
    })
}
