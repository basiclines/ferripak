use super::{
    entities::{BAG_SIZE, Board, Coord, GameMode, Gravity, Shard},
    physics::can_place,
    state::{
        BotState, Gameplay, PieceQueueState, ProgressionState, RunState, TimingState, WellState,
    },
};

pub const MAGIC: [u8; 4] = *b"TWD3";
pub const VERSION: u16 = 1;
pub const HEADER_LEN: usize = 20;
pub const PAYLOAD_LEN: usize = 416;
pub const ENCODED_LEN: usize = HEADER_LEN + PAYLOAD_LEN;
pub const STATE_CAPACITY: usize = 4_116;
pub const HIGH_SCORE_LEN: usize = 16;
pub const HIGH_SCORE_MAGIC: [u8; 4] = *b"TWH1";
const BOARD_OFFSET: usize = 64;
const ACTIVE_OFFSET: usize = 192;
const HELD_OFFSET: usize = 208;
const BAG_OFFSET: usize = 224;
const BUTTON_MASK: u16 = 0x0fff;

struct DecodedPieces {
    board: Board,
    active: Option<Shard>,
    held: Option<Shard>,
    bag: [Shard; BAG_SIZE],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    InvalidHeader,
    InvalidChecksum,
    InvalidState,
}

pub fn encode_high_score(score: u64) -> [u8; HIGH_SCORE_LEN] {
    let mut encoded = [0; HIGH_SCORE_LEN];
    encoded[..4].copy_from_slice(&HIGH_SCORE_MAGIC);
    put_u64(&mut encoded, 4, score);
    let checksum = crc32(&encoded[..12]);
    put_u32(&mut encoded, 12, checksum);
    encoded
}

pub fn decode_high_score(bytes: &[u8]) -> Result<u64, SaveError> {
    if bytes.len() != HIGH_SCORE_LEN {
        return Err(SaveError::InvalidLength);
    }
    if bytes[..4] != HIGH_SCORE_MAGIC {
        return Err(SaveError::InvalidMagic);
    }
    if crc32(&bytes[..12]) != get_u32(bytes, 12) {
        return Err(SaveError::InvalidChecksum);
    }
    Ok(get_u64(bytes, 4))
}

pub(crate) fn encode_gameplay(game: &Gameplay) -> Vec<u8> {
    let mut payload = [0u8; PAYLOAD_LEN];
    encode_payload(game, &mut payload);
    let checksum = crc32(&payload);
    let mut encoded = vec![0u8; ENCODED_LEN];
    encoded[..4].copy_from_slice(&MAGIC);
    put_u16(&mut encoded, 4, VERSION);
    put_u16(&mut encoded, 6, HEADER_LEN as u16);
    put_u32(&mut encoded, 8, PAYLOAD_LEN as u32);
    put_u32(&mut encoded, 12, checksum);
    put_u32(&mut encoded, 16, 0);
    encoded[HEADER_LEN..].copy_from_slice(&payload);
    encoded
}

pub(crate) fn decode_gameplay(bytes: &[u8]) -> Result<Gameplay, SaveError> {
    if bytes.len() != ENCODED_LEN {
        return Err(SaveError::InvalidLength);
    }
    if bytes[..4] != MAGIC {
        return Err(SaveError::InvalidMagic);
    }
    if get_u16(bytes, 4) != VERSION {
        return Err(SaveError::UnsupportedVersion);
    }
    if get_u16(bytes, 6) as usize != HEADER_LEN
        || get_u32(bytes, 8) as usize != PAYLOAD_LEN
        || get_u32(bytes, 16) != 0
    {
        return Err(SaveError::InvalidHeader);
    }
    let payload = &bytes[HEADER_LEN..];
    if crc32(payload) != get_u32(bytes, 12) {
        return Err(SaveError::InvalidChecksum);
    }
    decode_payload(payload)
}

fn encode_payload(game: &Gameplay, payload: &mut [u8; PAYLOAD_LEN]) {
    payload[0] = game.run.mode as u8;
    payload[1] = game.run.prior_mode as u8;
    payload[2] = game.well.gravity as u8;
    payload[3] = u8::from(game.queue.hold_used) | (u8::from(game.bot.active) << 1);
    put_u64(payload, 4, game.run.frame);
    put_u64(payload, 12, game.progression.score);
    put_u64(payload, 20, game.progression.best_score);
    put_u16(payload, 28, game.progression.stage);
    put_u16(
        payload,
        30,
        (game.progression.stage_layers as u16) << 8 | game.progression.combo.min(255),
    );
    payload[32] = game.progression.charge.min(4);
    put_u16(payload, 33, game.timing.gravity_counter);
    payload[35] = game.timing.lock_frames;
    payload[36] = game.timing.lock_resets;
    payload[37] = game.timing.repeat_u;
    payload[38] = game.timing.repeat_v;
    payload[39] = game.timing.rotation_cooldown;
    payload[40] = game.timing.clear_timer;
    payload[41] = game.timing.clear_layers;
    payload[42] = game.queue.bag_cursor;
    payload[43] = game.timing.buffer_move as u8;
    payload[44] = game.timing.buffer_rotation as u8;
    payload[45] = game.timing.buffer_age;
    put_u16(payload, 46, game.timing.previous_buttons & BUTTON_MASK);
    put_u32(payload, 48, game.queue.rng_state);
    put_u32(payload, 52, game.bot.rng_state);
    encode_board(&game.well.board, &mut payload[BOARD_OFFSET..ACTIVE_OFFSET]);
    encode_shard(
        game.well.active.unwrap_or_default(),
        &mut payload[ACTIVE_OFFSET..HELD_OFFSET],
    );
    if let Some(held) = game.well.held {
        encode_shard(held, &mut payload[HELD_OFFSET..BAG_OFFSET]);
    } else {
        payload[HELD_OFFSET + 15] = u8::MAX;
    }
    for (index, piece) in game.queue.bag.iter().copied().enumerate() {
        let start = BAG_OFFSET + index * 16;
        encode_shard(piece, &mut payload[start..start + 12]);
        payload[start + 12] = piece.orientation;
        payload[start + 13] = piece.family;
        payload[start + 14] = 1;
    }
}

fn decode_payload(payload: &[u8]) -> Result<Gameplay, SaveError> {
    if payload.len() != PAYLOAD_LEN {
        return Err(SaveError::InvalidLength);
    }
    if payload[3] & !3 != 0
        || payload[32] > 4
        || payload[36] > 8
        || payload[37] > 64
        || payload[38] > 64
        || payload[39] > 12
        || payload[40] > 18
        || payload[41] > 8
        || payload[42] > BAG_SIZE as u8
        || !valid_buffer(payload[43] as i8)
        || !valid_buffer(payload[44] as i8)
        || payload[45] > 6
        || get_u16(payload, 46) & !BUTTON_MASK != 0
        || payload[56..64].iter().any(|byte| *byte != 0)
    {
        return Err(SaveError::InvalidState);
    }
    let mode = GameMode::try_from(payload[0]).map_err(|_| SaveError::InvalidState)?;
    let prior_mode = GameMode::try_from(payload[1]).map_err(|_| SaveError::InvalidState)?;
    let gravity = Gravity::try_from(payload[2]).map_err(|_| SaveError::InvalidState)?;
    let packed_combo = get_u16(payload, 30);
    let stage_layers = (packed_combo >> 8) as u8;
    let combo = packed_combo & 0xff;
    if stage_layers >= 10 {
        return Err(SaveError::InvalidState);
    }

    let pieces = decode_pieces(payload, mode, prior_mode, gravity)?;
    let stage = get_u16(payload, 28);
    let total_clears = u32::from(stage) * 10 + u32::from(stage_layers);
    Ok(Gameplay {
        run: RunState {
            frame: get_u64(payload, 4),
            mode,
            prior_mode,
            event_flags: 0,
        },
        progression: ProgressionState {
            score: get_u64(payload, 12),
            best_score: get_u64(payload, 20),
            stage,
            combo,
            charge: payload[32],
            stage_layers,
            total_clears,
        },
        well: WellState {
            gravity,
            board: pieces.board,
            active: pieces.active,
            held: pieces.held,
        },
        queue: PieceQueueState {
            bag: pieces.bag,
            bag_cursor: payload[42],
            rng_state: get_u32(payload, 48),
            spawn_serial: 0,
            locks: 0,
            hold_used: payload[3] & 1 != 0,
        },
        timing: TimingState {
            gravity_counter: get_u16(payload, 33),
            lock_frames: payload[35],
            lock_resets: payload[36],
            repeat_u: payload[37],
            repeat_v: payload[38],
            rotation_cooldown: payload[39],
            clear_timer: payload[40],
            clear_layers: payload[41],
            buffer_move: payload[43] as i8,
            buffer_rotation: payload[44] as i8,
            buffer_age: payload[45],
            previous_buttons: get_u16(payload, 46),
        },
        bot: BotState {
            rng_state: get_u32(payload, 52),
            active: payload[3] & 2 != 0,
            target: None,
        },
    })
}

fn decode_pieces(
    payload: &[u8],
    mode: GameMode,
    prior_mode: GameMode,
    gravity: Gravity,
) -> Result<DecodedPieces, SaveError> {
    let board = decode_board(&payload[BOARD_OFFSET..ACTIVE_OFFSET])?;
    let active_required =
        mode == GameMode::Playing || (mode == GameMode::Paused && prior_mode == GameMode::Playing);
    let active_bytes = &payload[ACTIVE_OFFSET..HELD_OFFSET];
    let mut active = if active_bytes.iter().all(|byte| *byte == 0) {
        None
    } else {
        Some(decode_shard(active_bytes, 0)?)
    };
    let active_present = active.is_some();
    if active_required && !active_present
        || matches!(mode, GameMode::Title | GameMode::GameOver) && active_present
        || mode == GameMode::Paused
            && !matches!(prior_mode, GameMode::Playing | GameMode::StageClear)
    {
        return Err(SaveError::InvalidState);
    }
    let mut held = decode_optional_shard(&payload[HELD_OFFSET..BAG_OFFSET])?;
    let mut bag = [Shard::default(); BAG_SIZE];
    for (index, piece) in bag.iter_mut().enumerate() {
        let start = BAG_OFFSET + index * 16;
        if payload[start + 14] != 1 || payload[start + 15] != 0 {
            return Err(SaveError::InvalidState);
        }
        let decoded = decode_shard(&payload[start..start + 12], payload[start + 12])?;
        if payload[start + 13] >= BAG_SIZE as u8 {
            return Err(SaveError::InvalidState);
        }
        *piece = Shard {
            family: payload[start + 13],
            ..decoded
        };
    }
    assign_family(&bag, &mut active)?;
    assign_family(&bag, &mut held)?;
    let clear_pending = mode == GameMode::StageClear
        || mode == GameMode::Paused && prior_mode == GameMode::StageClear;
    if clear_pending != (payload[40] > 0)
        || clear_pending != (payload[41] > 0)
        || active.is_some_and(|piece| !can_place(&board, piece, gravity))
    {
        return Err(SaveError::InvalidState);
    }
    Ok(DecodedPieces {
        board,
        active,
        held,
        bag,
    })
}

fn assign_family(bag: &[Shard; BAG_SIZE], shard: &mut Option<Shard>) -> Result<(), SaveError> {
    if let Some(shard) = shard {
        shard.family = bag
            .iter()
            .find(|candidate| candidate.cells == shard.cells)
            .map(|candidate| candidate.family)
            .ok_or(SaveError::InvalidState)?;
    }
    Ok(())
}

fn valid_buffer(value: i8) -> bool {
    (-1..=3).contains(&value)
}

fn encode_board(board: &Board, bytes: &mut [u8]) {
    for (word_index, word) in board.words.iter().copied().enumerate() {
        bytes[word_index * 8..word_index * 8 + 8].copy_from_slice(&word.to_le_bytes());
    }
}

fn decode_board(bytes: &[u8]) -> Result<Board, SaveError> {
    if bytes.len() != 128 {
        return Err(SaveError::InvalidLength);
    }
    let mut board = Board::default();
    for (index, chunk) in bytes.chunks_exact(8).enumerate() {
        board.words[index] = u64::from_le_bytes(chunk.try_into().expect("fixed board word"));
    }
    Ok(board)
}

fn encode_shard(shard: Shard, bytes: &mut [u8]) {
    for (index, cell) in shard.cells.iter().enumerate() {
        let start = index * 3;
        bytes[start] = cell.x as u8;
        bytes[start + 1] = cell.y as u8;
        bytes[start + 2] = cell.z as u8;
    }
    if bytes.len() == 16 {
        bytes[12] = shard.anchor.x as u8;
        bytes[13] = shard.anchor.y as u8;
        bytes[14] = shard.anchor.z as u8;
        bytes[15] = shard.orientation;
    }
}

fn decode_shard(bytes: &[u8], orientation: u8) -> Result<Shard, SaveError> {
    let cells = core::array::from_fn(|index| {
        let start = index * 3;
        Coord::new(
            bytes[start] as i8,
            bytes[start + 1] as i8,
            bytes[start + 2] as i8,
        )
    });
    if cells
        .iter()
        .any(|cell| !(-4..=4).contains(&cell.x) || !(-4..=4).contains(&cell.y) || cell.z != 0)
        || cells
            .iter()
            .enumerate()
            .any(|(index, cell)| cells[..index].contains(cell))
    {
        return Err(SaveError::InvalidState);
    }
    let (anchor, orientation) = if bytes.len() == 16 {
        (
            Coord::new(bytes[12] as i8, bytes[13] as i8, bytes[14] as i8),
            bytes[15],
        )
    } else {
        (Coord::default(), orientation)
    };
    if orientation > 3
        || anchor.x < -1
        || anchor.x > 8
        || anchor.y < -1
        || anchor.y > 16
        || anchor.z < -1
        || anchor.z > 8
    {
        return Err(SaveError::InvalidState);
    }
    Ok(Shard {
        cells,
        anchor,
        orientation,
        family: 0,
    })
}

fn decode_optional_shard(bytes: &[u8]) -> Result<Option<Shard>, SaveError> {
    if bytes.len() != 16 {
        return Err(SaveError::InvalidLength);
    }
    if bytes[15] == u8::MAX {
        if bytes[..15].iter().any(|byte| *byte != 0) {
            return Err(SaveError::InvalidState);
        }
        return Ok(None);
    }
    decode_shard(bytes, 0).map(Some)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn get_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().expect("fixed u16"))
}

fn get_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("fixed u32"))
}

fn get_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("fixed u64"))
}
