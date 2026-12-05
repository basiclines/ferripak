const MAGIC: &[u8; 4] = b"HCP3";
const VERSION: u16 = 1;
const HEADER_SIZE: u16 = 16;
const PAYLOAD_SIZE: u32 = 7_856;
pub const SAVE_SIZE: usize = 7_872;
const RECORD_END: usize = 26;
const PAYLOAD_START: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveRecord {
    pub score: u32,
    pub best_score: u32,
    pub wave: u16,
}

impl SaveRecord {
    pub fn encode(self) -> [u8; SAVE_SIZE] {
        let mut bytes = [0; SAVE_SIZE];
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
        bytes[6..8].copy_from_slice(&HEADER_SIZE.to_le_bytes());
        bytes[8..12].copy_from_slice(&PAYLOAD_SIZE.to_le_bytes());
        bytes[PAYLOAD_START..PAYLOAD_START + 4].copy_from_slice(&self.score.to_le_bytes());
        bytes[PAYLOAD_START + 4..PAYLOAD_START + 8].copy_from_slice(&self.best_score.to_le_bytes());
        bytes[PAYLOAD_START + 8..RECORD_END].copy_from_slice(&self.wave.to_le_bytes());
        let checksum = crc32(&bytes[PAYLOAD_START..]);
        bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SaveError> {
        if bytes.len() != SAVE_SIZE {
            return Err(SaveError::InvalidLength);
        }
        if &bytes[..4] != MAGIC {
            return Err(SaveError::InvalidMagic);
        }
        if u16::from_le_bytes([bytes[4], bytes[5]]) != VERSION {
            return Err(SaveError::UnsupportedVersion);
        }
        if u16::from_le_bytes([bytes[6], bytes[7]]) != HEADER_SIZE
            || u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) != PAYLOAD_SIZE
        {
            return Err(SaveError::InvalidHeader);
        }
        if u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]])
            != crc32(&bytes[PAYLOAD_START..])
        {
            return Err(SaveError::InvalidChecksum);
        }
        if bytes[RECORD_END..].iter().any(|byte| *byte != 0) {
            return Err(SaveError::NonzeroReservedBytes);
        }

        Ok(Self {
            score: u32::from_le_bytes(bytes[16..20].try_into().expect("fixed field width")),
            best_score: u32::from_le_bytes(bytes[20..24].try_into().expect("fixed field width")),
            wave: u16::from_le_bytes(bytes[24..26].try_into().expect("fixed field width")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    InvalidHeader,
    InvalidChecksum,
    NonzeroReservedBytes,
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
