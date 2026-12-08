use super::{
    rules::INTERMISSION_TIMER_BASE,
    state::{GameMode, GameState},
};
mod decode;
mod record;

pub use record::{PersistentRecord, decode_record, encode_record};

pub const HEADER_SIZE: usize = 16;
pub const PAYLOAD_SIZE: usize = 128;
pub const SAVE_SIZE: usize = HEADER_SIZE + PAYLOAD_SIZE;
pub const RECORD_SIZE: usize = 24;
const MAGIC: &[u8; 4] = b"GLC1";
const RECORD_MAGIC: &[u8; 4] = b"GLR1";
const VERSION: u16 = 1;
const VALID_BUTTON_MASK: u16 = 0x03ff;
const LONG_PATTERN: u16 = 1 << 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    InvalidHeader,
    InvalidChecksum,
    InvalidEnum,
    InvalidFlags,
    InvalidState,
    InvalidReserved,
}

pub fn encode_state(state: &GameState) -> [u8; SAVE_SIZE] {
    let mut payload = [0; PAYLOAD_SIZE];
    payload[0] = state.run.mode as u8;
    payload[1] = state.run.camera_mode as u8;
    payload[2] = state.run.stage;
    payload[3] = state.run.wave;
    payload[4] = state.player.hearts;
    payload[5] = state.objectives.combo;
    payload[6] = state.objectives.ribbon_charges;
    payload[7] = flags_for(state);
    write_i32(&mut payload, 8, state.player.position.x);
    write_i32(&mut payload, 12, state.player.position.y);
    payload[16] = state
        .input
        .buffered_direction
        .map_or(0xff, |value| value as u8);
    payload[17] = state.input.buffer_age;
    payload[18] = state.player.heading as u8;
    payload[19] = state.player.collision_grace;
    write_u32(&mut payload, 20, state.run.score);
    write_u32(&mut payload, 24, state.run.best_score);
    write_u32(&mut payload, 28, state.timing.elapsed_ticks);
    write_u32(&mut payload, 32, state.timing.wave_ticks_remaining);
    write_u32(&mut payload, 36, state.world.rng_state);
    write_u64(&mut payload, 40, state.objectives.collected_mask);
    let mut gate_charges = state.objectives.gate_charges;
    gate_charges[0] = state.objectives.gate.charge;
    payload[48..52].copy_from_slice(&gate_charges);

    for (index, hunter) in state.enemies.hunters.iter().enumerate() {
        let offset = 52 + index * 10;
        write_i32(&mut payload, offset, hunter.position.x);
        write_i32(&mut payload, offset + 4, hunter.position.y);
        payload[offset + 8] = hunter.behavior as u8;
        payload[offset + 9] = hunter.decision_timer;
    }

    if let Some(ribbon) = state.objectives.ribbon {
        write_i32(&mut payload, 92, ribbon.origin.x);
        write_i32(&mut payload, 96, ribbon.origin.y);
        payload[100] = ribbon.heading as u8;
        payload[101] = ribbon.length;
        payload[102..104].copy_from_slice(&ribbon.ticks_remaining.to_le_bytes());
        payload[104] = ribbon.gate_id;
    }
    payload[106] = state.enemies.warden_plates;
    payload[107] = state.enemies.warden_phase;
    payload[108..110].copy_from_slice(&state.input.held_mask.to_le_bytes());
    payload[110..112].copy_from_slice(&state.timing.mode_timer.to_le_bytes());
    write_u32(&mut payload, 112, state.world.stage_seed);
    write_u32(&mut payload, 116, state.world.wave_seed);
    payload[120..122].copy_from_slice(&state.enemies.warden_phase_timer.to_le_bytes());
    encode_payload(&payload)
}

pub fn load_state(state: &mut GameState, bytes: &[u8]) -> Result<(), SaveError> {
    let decoded = decode_state(bytes)?;
    *state = decoded;
    Ok(())
}

pub fn decode_state(bytes: &[u8]) -> Result<GameState, SaveError> {
    decode::decode_state(bytes)
}

pub fn encode_payload(payload: &[u8; PAYLOAD_SIZE]) -> [u8; SAVE_SIZE] {
    envelope(MAGIC, payload)
}

pub fn decode_payload(bytes: &[u8]) -> Result<[u8; PAYLOAD_SIZE], SaveError> {
    decode_envelope(bytes, MAGIC)
}

fn flags_for(state: &GameState) -> u8 {
    u8::from(state.run.mode == GameMode::Paused && state.run.resume_mode == GameMode::StageClear)
        | (u8::from(state.objectives.ribbon.is_some()) << 1)
        | (u8::from(state.enemies.warden_plates > 0) << 2)
}

fn envelope<const N: usize, const M: usize>(magic: &[u8; 4], payload: &[u8; N]) -> [u8; M] {
    let mut bytes = [0; M];
    bytes[..4].copy_from_slice(magic);
    bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(HEADER_SIZE as u16).to_le_bytes());
    bytes[8..12].copy_from_slice(&(N as u32).to_le_bytes());
    bytes[HEADER_SIZE..].copy_from_slice(payload);
    let checksum = crc32(&bytes[HEADER_SIZE..]);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

fn decode_envelope<const N: usize>(bytes: &[u8], magic: &[u8; 4]) -> Result<[u8; N], SaveError> {
    if bytes.len() != N + HEADER_SIZE {
        return Err(SaveError::InvalidLength);
    }
    if &bytes[..4] != magic {
        return Err(SaveError::InvalidMagic);
    }
    if u16::from_le_bytes([bytes[4], bytes[5]]) != VERSION {
        return Err(SaveError::UnsupportedVersion);
    }
    let header_size = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let payload_size = read_u32(bytes, 8) as usize;
    if header_size != HEADER_SIZE || payload_size != N {
        return Err(SaveError::InvalidHeader);
    }
    if crc32(&bytes[HEADER_SIZE..]) != read_u32(bytes, 12) {
        return Err(SaveError::InvalidChecksum);
    }
    let mut payload = [0; N];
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

fn read_i32(bytes: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

fn write_i32(bytes: &mut [u8], offset: usize, value: i32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}
