pub const HEADER_SIZE: usize = 16;
pub const PAYLOAD_SIZE: usize = 128;
pub const SAVE_SIZE: usize = HEADER_SIZE + PAYLOAD_SIZE;
const MAGIC: &[u8; 4] = b"GLC1";
const VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    InvalidHeader,
    InvalidChecksum,
}

pub fn encode_payload(payload: &[u8; PAYLOAD_SIZE]) -> [u8; SAVE_SIZE] {
    let mut bytes = [0; SAVE_SIZE];
    bytes[..4].copy_from_slice(MAGIC);
    bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(HEADER_SIZE as u16).to_le_bytes());
    bytes[8..12].copy_from_slice(&(PAYLOAD_SIZE as u32).to_le_bytes());
    bytes[HEADER_SIZE..].copy_from_slice(payload);
    let checksum = crc32(&bytes[HEADER_SIZE..]);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn decode_payload(bytes: &[u8]) -> Result<[u8; PAYLOAD_SIZE], SaveError> {
    if bytes.len() != SAVE_SIZE {
        return Err(SaveError::InvalidLength);
    }
    if &bytes[..4] != MAGIC {
        return Err(SaveError::InvalidMagic);
    }
    if u16::from_le_bytes([bytes[4], bytes[5]]) != VERSION {
        return Err(SaveError::UnsupportedVersion);
    }
    let header_size = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let payload_size = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    if header_size != HEADER_SIZE || payload_size != PAYLOAD_SIZE {
        return Err(SaveError::InvalidHeader);
    }
    let expected = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if crc32(&bytes[HEADER_SIZE..]) != expected {
        return Err(SaveError::InvalidChecksum);
    }
    let mut payload = [0; PAYLOAD_SIZE];
    payload.copy_from_slice(&bytes[HEADER_SIZE..]);
    Ok(payload)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0_u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}
