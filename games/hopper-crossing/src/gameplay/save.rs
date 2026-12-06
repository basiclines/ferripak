use super::{
    entities::{Courier, Direction, GridPosition},
    state::{
        CameraMode, CourierHistory, GameMode, GameState, HISTORY_TICKS, HistoryRecord, RunHistory,
        WorldHistory,
    },
};

const MAGIC: &[u8; 4] = b"HCP3";
const VERSION: u16 = 1;
const HEADER_SIZE: u16 = 16;
const PAYLOAD_SIZE: usize = 7_856;
const CURRENT_START: usize = 16;
const CURRENT_SIZE: usize = 128;
const HISTORY_START: usize = CURRENT_START + CURRENT_SIZE;
const HISTORY_RECORD_SIZE: usize = 64;
const HISTORY_META_START: usize = HISTORY_START + HISTORY_TICKS * HISTORY_RECORD_SIZE;
const RECORD_END: usize = 26;
const CAMERA_MODE_SHIFT: u8 = 3;
const SAVED_MODE_MASK: u8 = 0x07;
const SAVED_CAMERA_MASK: u8 = 0x08;
pub const SAVE_SIZE: usize = 7_872;
pub const STATE_CAPACITY: usize = 8_192;
pub const PERSISTENT_SIZE: usize = 24;

const PERSISTENT_MAGIC: &[u8; 4] = b"HCR1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveRecord {
    pub score: u32,
    pub best_score: u32,
    pub wave: u16,
}

impl SaveRecord {
    pub fn encode(self) -> [u8; SAVE_SIZE] {
        let mut bytes = [0; SAVE_SIZE];
        write_header(&mut bytes);
        bytes[16..20].copy_from_slice(&self.score.to_le_bytes());
        bytes[20..24].copy_from_slice(&self.best_score.to_le_bytes());
        bytes[24..26].copy_from_slice(&self.wave.to_le_bytes());
        let checksum = crc32(&bytes[16..]);
        bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SaveError> {
        validate_envelope(bytes)?;
        if bytes[RECORD_END..].iter().any(|byte| *byte != 0) {
            return Err(SaveError::NonzeroReservedBytes);
        }
        Ok(Self {
            score: read_u32(bytes, 16),
            best_score: read_u32(bytes, 20),
            wave: read_u16(bytes, 24),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersistentRecord {
    pub best_score: u32,
    pub wave: u16,
}

impl PersistentRecord {
    pub fn encode(self) -> [u8; PERSISTENT_SIZE] {
        let mut bytes = [0; PERSISTENT_SIZE];
        bytes[..4].copy_from_slice(PERSISTENT_MAGIC);
        write_u16(&mut bytes, 4, VERSION);
        write_u16(&mut bytes, 6, PERSISTENT_SIZE as u16);
        write_u32(&mut bytes, 8, self.best_score);
        write_u16(&mut bytes, 12, self.wave);
        let checksum = crc32(&bytes[..20]);
        write_u32(&mut bytes, 20, checksum);
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SaveError> {
        if bytes.len() < PERSISTENT_SIZE {
            return Err(SaveError::InvalidLength);
        }
        if &bytes[..4] != PERSISTENT_MAGIC {
            return Err(SaveError::InvalidMagic);
        }
        if read_u16(bytes, 4) != VERSION {
            return Err(SaveError::UnsupportedVersion);
        }
        if usize::from(read_u16(bytes, 6)) != PERSISTENT_SIZE
            || bytes[14..20].iter().any(|byte| *byte != 0)
        {
            return Err(SaveError::InvalidHeader);
        }
        if read_u32(bytes, 20) != crc32(&bytes[..20]) {
            return Err(SaveError::InvalidChecksum);
        }
        Ok(Self {
            best_score: read_u32(bytes, 8),
            wave: read_u16(bytes, 12),
        })
    }
}

pub fn save_state(state: &GameState) -> [u8; SAVE_SIZE] {
    encode_state(state)
}

pub fn encode_state(state: &GameState) -> [u8; SAVE_SIZE] {
    let mut bytes = [0; SAVE_SIZE];
    write_header(&mut bytes);
    encode_current(
        state,
        &mut bytes[CURRENT_START..CURRENT_START + CURRENT_SIZE],
    );

    let count = usize::from(state.rewind.history_count).min(HISTORY_TICKS);
    let oldest = (usize::from(state.rewind.history_head) + HISTORY_TICKS - count) % HISTORY_TICKS;
    for index in 0..count {
        let record = state.rewind.history[(oldest + index) % HISTORY_TICKS];
        let start = HISTORY_START + index * HISTORY_RECORD_SIZE;
        encode_history(record, &mut bytes[start..start + HISTORY_RECORD_SIZE]);
    }
    let serialized_head = (count % HISTORY_TICKS) as u16;
    bytes[HISTORY_META_START..HISTORY_META_START + 2]
        .copy_from_slice(&serialized_head.to_le_bytes());
    bytes[HISTORY_META_START + 2..HISTORY_META_START + 4]
        .copy_from_slice(&(count as u16).to_le_bytes());
    let checksum = crc32(&bytes[16..]);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn load_state(state: &mut GameState, bytes: &[u8]) -> Result<(), SaveError> {
    let mut decoded = decode_state(bytes)?;
    decoded.best_score = state.best_score;
    *state = decoded;
    Ok(())
}

pub fn decode_state(bytes: &[u8]) -> Result<GameState, SaveError> {
    validate_envelope(bytes)?;
    let mut state = decode_current(&bytes[CURRENT_START..CURRENT_START + CURRENT_SIZE])?;
    decode_history_section(&mut state, bytes)?;
    Ok(state)
}

fn decode_current(current: &[u8]) -> Result<GameState, SaveError> {
    let mode = GameMode::from_code(current[0] & SAVED_MODE_MASK).ok_or(SaveError::InvalidState)?;
    let camera_code = (current[0] & SAVED_CAMERA_MASK) >> CAMERA_MODE_SHIFT;
    let camera_mode = CameraMode::from_code(camera_code).ok_or(SaveError::InvalidState)?;
    let stage = current[1];
    let wave = current[2];
    let deliveries = current[3];
    let target = current[4];
    let lives = current[5];
    let combo = current[6];
    let charge_units = current[7];
    let flags = current[23];
    let pending_code = current[21] as i8;
    let pending = if pending_code == 0 {
        None
    } else {
        Some(Direction::from_save_code(pending_code).ok_or(SaveError::InvalidState)?)
    };
    if stage == 0
        || wave == 0
        || current[0] & !(SAVED_MODE_MASK | SAVED_CAMERA_MASK) != 0
        || deliveries > 3
        || target > 2
        || lives > 3
        || charge_units > 9
        || flags & !0x01 != 0
        || current[20] > 10
        || current[22] > 8
        || current[24] > 3
        || current[25] > 6
    {
        return Err(SaveError::InvalidState);
    }

    let mut state = GameState::with_seed(read_u32(current, 40), mode);
    state.camera_mode = camera_mode;
    state.run.stage = stage;
    state.run.wave = wave;
    state.run.deliveries = deliveries;
    state.run.target = target;
    state.run.combo = combo;
    state.run.timer_ticks = read_u16(current, 32);
    state.run.stage_clear_ticks = read_u16(current, 34);
    state.tick = read_u32(current, 36);
    state.run.stage_seed = read_u32(current, 40);
    state.run.rng_state = read_u32(current, 44);
    for (index, phase) in state.world.lane_phases.iter_mut().enumerate() {
        *phase = read_u16(current, 48 + index * 2);
    }
    state.world.pickup_mask = read_u32(current, 68);
    state.world.carrier_lane = current[72] as i8;
    state.world.carrier_slot = current[73];
    state.world.carrier_offset = read_u16(current, 74);
    if !(-1..=4).contains(&state.world.carrier_lane) {
        return Err(SaveError::InvalidState);
    }
    state.rewind.committed_lives = read_u32(current, 76);
    state
        .rewind
        .reward_ledger
        .copy_from_slice(&current[80..128]);
    state.world.held_input = read_u16(current, 26);
    state.score = read_u32(current, 28);
    state.courier = Courier {
        position: GridPosition::from_q8(read_i16(current, 8), read_i16(current, 10)),
        lives,
        rewind_charges: charge_units,
        current_q8: (read_i16(current, 8), read_i16(current, 10)),
        hop_from_q8: (read_i16(current, 12), read_i16(current, 14)),
        hop_to_q8: (read_i16(current, 16), read_i16(current, 18)),
        hop_elapsed: current[20],
        pending,
        pending_age: current[22],
        landing_grace: current[24],
        lethal_grace: current[25],
    };
    if flags & 1 == 0 && state.courier.hop_elapsed != 0 {
        return Err(SaveError::InvalidState);
    }
    if flags & 1 != 0 && state.courier.hop_elapsed == 0 {
        return Err(SaveError::InvalidState);
    }
    Ok(state)
}

fn decode_history_section(state: &mut GameState, bytes: &[u8]) -> Result<(), SaveError> {
    state.rewind.history = [HistoryRecord::default(); HISTORY_TICKS];
    let head = read_u16(bytes, HISTORY_META_START);
    let count = usize::from(read_u16(bytes, HISTORY_META_START + 2));
    if count > HISTORY_TICKS || head != (count % HISTORY_TICKS) as u16 {
        return Err(SaveError::InvalidHistory);
    }
    for index in 0..HISTORY_TICKS {
        let start = HISTORY_START + index * HISTORY_RECORD_SIZE;
        let record_bytes = &bytes[start..start + HISTORY_RECORD_SIZE];
        if index < count {
            state.rewind.history[index] = decode_history(record_bytes)?;
        } else if record_bytes.iter().any(|byte| *byte != 0) {
            return Err(SaveError::NonzeroReservedBytes);
        }
    }
    if bytes[HISTORY_META_START + 4..SAVE_SIZE]
        .iter()
        .any(|byte| *byte != 0)
    {
        return Err(SaveError::NonzeroReservedBytes);
    }
    state.rewind.history_count = count as u16;
    state.rewind.history_head = head;
    Ok(())
}

fn encode_current(state: &GameState, current: &mut [u8]) {
    current[0] = state.mode as u8 | ((state.camera_mode as u8) << CAMERA_MODE_SHIFT);
    current[1] = state.run.stage;
    current[2] = state.run.wave;
    current[3] = state.run.deliveries;
    current[4] = state.run.target;
    current[5] = state.courier.lives;
    current[6] = state.run.combo;
    current[7] = state.courier.rewind_charges;
    write_i16(current, 8, state.courier.current_q8.0);
    write_i16(current, 10, state.courier.current_q8.1);
    write_i16(current, 12, state.courier.hop_from_q8.0);
    write_i16(current, 14, state.courier.hop_from_q8.1);
    write_i16(current, 16, state.courier.hop_to_q8.0);
    write_i16(current, 18, state.courier.hop_to_q8.1);
    current[20] = state.courier.hop_elapsed;
    current[21] = state.courier.pending.map_or(0, Direction::save_code) as u8;
    current[22] = state.courier.pending_age;
    current[23] = u8::from(state.courier.hopping());
    current[24] = state.courier.landing_grace;
    current[25] = state.courier.lethal_grace;
    write_u16(current, 26, state.world.held_input);
    write_u32(current, 28, state.score);
    write_u16(current, 32, state.run.timer_ticks);
    write_u16(current, 34, state.run.stage_clear_ticks);
    write_u32(current, 36, state.tick);
    write_u32(current, 40, state.run.stage_seed);
    write_u32(current, 44, state.run.rng_state);
    for (index, phase) in state.world.lane_phases.iter().enumerate() {
        write_u16(current, 48 + index * 2, *phase);
    }
    write_u32(current, 68, state.world.pickup_mask);
    current[72] = state.world.carrier_lane as u8;
    current[73] = state.world.carrier_slot;
    write_u16(current, 74, state.world.carrier_offset);
    write_u32(current, 76, state.rewind.committed_lives);
    current[80..128].copy_from_slice(&state.rewind.reward_ledger);
}

fn encode_history(record: HistoryRecord, bytes: &mut [u8]) {
    write_u32(bytes, 0, record.tick);
    write_i16(bytes, 4, record.courier.current_q8.0);
    write_i16(bytes, 6, record.courier.current_q8.1);
    write_i16(bytes, 8, record.courier.hop_from_q8.0);
    write_i16(bytes, 10, record.courier.hop_from_q8.1);
    write_i16(bytes, 12, record.courier.hop_to_q8.0);
    write_i16(bytes, 14, record.courier.hop_to_q8.1);
    bytes[16] = record.courier.hop_elapsed;
    bytes[17] = record.courier.player_flags;
    bytes[18] = record.run.target;
    bytes[19] = record.run.deliveries;
    write_u32(bytes, 20, record.run.score);
    write_u16(bytes, 24, record.run.timer_ticks);
    bytes[26] = record.courier.lives;
    bytes[27] = record.run.combo;
    for (index, phase) in record.world.lane_phases.iter().enumerate() {
        write_u16(bytes, 28 + index * 2, *phase);
    }
    write_u32(bytes, 48, record.world.pickup_mask);
    bytes[52] = record.world.carrier_lane as u8;
    bytes[53] = record.world.carrier_slot;
    write_u16(bytes, 54, record.world.carrier_offset);
    write_u32(bytes, 56, record.run.rng_state);
    write_u16(bytes, 60, record.world.held_input);
}

fn decode_history(bytes: &[u8]) -> Result<HistoryRecord, SaveError> {
    if bytes[62..64].iter().any(|byte| *byte != 0)
        || bytes[17] & !0x07 != 0
        || bytes[16] > 10
        || bytes[18] > 2
        || bytes[19] > 3
        || bytes[26] > 3
        || !(-1..=4).contains(&(bytes[52] as i8))
    {
        return Err(SaveError::InvalidHistory);
    }
    let mut lane_phases = [0; 10];
    for (index, phase) in lane_phases.iter_mut().enumerate() {
        *phase = read_u16(bytes, 28 + index * 2);
    }
    Ok(HistoryRecord {
        tick: read_u32(bytes, 0),
        courier: CourierHistory {
            current_q8: (read_i16(bytes, 4), read_i16(bytes, 6)),
            hop_from_q8: (read_i16(bytes, 8), read_i16(bytes, 10)),
            hop_to_q8: (read_i16(bytes, 12), read_i16(bytes, 14)),
            hop_elapsed: bytes[16],
            player_flags: bytes[17],
            lives: bytes[26],
        },
        run: RunHistory {
            target: bytes[18],
            deliveries: bytes[19],
            score: read_u32(bytes, 20),
            timer_ticks: read_u16(bytes, 24),
            combo: bytes[27],
            rng_state: read_u32(bytes, 56),
        },
        world: WorldHistory {
            lane_phases,
            pickup_mask: read_u32(bytes, 48),
            carrier_lane: bytes[52] as i8,
            carrier_slot: bytes[53],
            carrier_offset: read_u16(bytes, 54),
            held_input: read_u16(bytes, 60),
        },
    })
}

fn write_header(bytes: &mut [u8; SAVE_SIZE]) {
    bytes[..4].copy_from_slice(MAGIC);
    bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&HEADER_SIZE.to_le_bytes());
    bytes[8..12].copy_from_slice(&(PAYLOAD_SIZE as u32).to_le_bytes());
}

fn validate_envelope(bytes: &[u8]) -> Result<(), SaveError> {
    if bytes.len() != SAVE_SIZE {
        return Err(SaveError::InvalidLength);
    }
    if &bytes[..4] != MAGIC {
        return Err(SaveError::InvalidMagic);
    }
    if read_u16(bytes, 4) != VERSION {
        return Err(SaveError::UnsupportedVersion);
    }
    if read_u16(bytes, 6) != HEADER_SIZE || read_u32(bytes, 8) as usize != PAYLOAD_SIZE {
        return Err(SaveError::InvalidHeader);
    }
    if read_u32(bytes, 12) != crc32(&bytes[16..]) {
        return Err(SaveError::InvalidChecksum);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    InvalidHeader,
    InvalidChecksum,
    NonzeroReservedBytes,
    InvalidState,
    InvalidHistory,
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

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_i16(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_i16(bytes: &mut [u8], offset: usize, value: i16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
