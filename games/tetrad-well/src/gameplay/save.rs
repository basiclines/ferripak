const MAGIC: [u8; 4] = *b"TWD3";
const VERSION: u16 = 0;
const ENCODED_LEN: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveState {
    pub frame: u64,
    pub score: u64,
    pub stage: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
}

impl SaveState {
    pub fn encode(self) -> [u8; ENCODED_LEN] {
        let mut bytes = [0; ENCODED_LEN];
        bytes[..4].copy_from_slice(&MAGIC);
        bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
        bytes[6..14].copy_from_slice(&self.frame.to_le_bytes());
        bytes[14..22].copy_from_slice(&self.score.to_le_bytes());
        bytes[22..24].copy_from_slice(&self.stage.to_le_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SaveError> {
        if bytes.len() != ENCODED_LEN {
            return Err(SaveError::InvalidLength);
        }
        if bytes[..4] != MAGIC {
            return Err(SaveError::InvalidMagic);
        }
        if u16::from_le_bytes([bytes[4], bytes[5]]) != VERSION {
            return Err(SaveError::UnsupportedVersion);
        }
        Ok(Self {
            frame: u64::from_le_bytes(bytes[6..14].try_into().expect("fixed-length frame")),
            score: u64::from_le_bytes(bytes[14..22].try_into().expect("fixed-length score")),
            stage: u16::from_le_bytes(bytes[22..24].try_into().expect("fixed-length stage")),
        })
    }
}
