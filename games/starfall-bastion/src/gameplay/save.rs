use crate::gameplay::{GameSnapshot, GameState, Polarity};

pub const SAVE_STATE_SIZE: usize = 936;
const FORMAT_VERSION: u16 = 1;
const MAGIC: &[u8; 4] = b"SFB3";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidHeader,
    InvalidChecksum,
    InvalidPayload,
}

pub fn encode(snapshot: &GameSnapshot) -> [u8; SAVE_STATE_SIZE] {
    let mut bytes = [0; SAVE_STATE_SIZE];
    bytes[..4].copy_from_slice(MAGIC);
    bytes[4..6].copy_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(SAVE_STATE_SIZE as u16).to_le_bytes());
    bytes[12..16].copy_from_slice(&snapshot.tick.to_le_bytes());
    bytes[16] = snapshot.state.to_byte();
    bytes[17] = snapshot.polarity.to_byte();
    bytes[18] = snapshot.lives;
    bytes[19] = snapshot.beam_charge;
    bytes[30..34].copy_from_slice(&snapshot.score.to_le_bytes());
    bytes[34..38].copy_from_slice(&snapshot.best_score.to_le_bytes());
    bytes[38..42].copy_from_slice(&snapshot.interceptor_x_q16.to_le_bytes());
    bytes[42..46].copy_from_slice(&snapshot.interceptor_velocity_q16.to_le_bytes());
    let checksum = crc32(&bytes[16..]);
    bytes[8..12].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn decode(bytes: &[u8]) -> Result<GameSnapshot, SaveError> {
    if bytes.len() != SAVE_STATE_SIZE {
        return Err(SaveError::InvalidLength);
    }
    if &bytes[..4] != MAGIC
        || u16::from_le_bytes([bytes[4], bytes[5]]) != FORMAT_VERSION
        || u16::from_le_bytes([bytes[6], bytes[7]]) as usize != SAVE_STATE_SIZE
    {
        return Err(SaveError::InvalidHeader);
    }
    let expected = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if crc32(&bytes[16..]) != expected {
        return Err(SaveError::InvalidChecksum);
    }
    if bytes[18] > 3 || bytes[19] > 100 || bytes[20..30].iter().any(|byte| *byte != 0) {
        return Err(SaveError::InvalidPayload);
    }
    let state = GameState::from_byte(bytes[16]).ok_or(SaveError::InvalidPayload)?;
    let polarity = Polarity::from_byte(bytes[17]).ok_or(SaveError::InvalidPayload)?;
    Ok(GameSnapshot {
        state,
        tick: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        interceptor_x_q16: i32::from_le_bytes([bytes[38], bytes[39], bytes[40], bytes[41]]),
        interceptor_velocity_q16: i32::from_le_bytes([bytes[42], bytes[43], bytes[44], bytes[45]]),
        score: u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]),
        best_score: u32::from_le_bytes([bytes[34], bytes[35], bytes[36], bytes[37]]),
        lives: bytes[18],
        polarity,
        beam_charge: bytes[19],
    })
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}
