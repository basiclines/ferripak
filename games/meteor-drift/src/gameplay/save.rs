use crate::gameplay::{GameMode, GameState, Skiff};

pub const SAVE_SIZE: usize = 8_208;
const HEADER_SIZE: usize = 16;
const PAYLOAD_SIZE: usize = 8_192;
const SKIFF_OFFSET: usize = 44;
const MODE_MAX: u8 = GameMode::GameOver as u8;

pub fn encode(state: &GameState) -> [u8; SAVE_SIZE] {
    let mut bytes = [0; SAVE_SIZE];
    bytes[..4].copy_from_slice(b"MDR3");
    bytes[4..6].copy_from_slice(&1u16.to_le_bytes());
    bytes[6..8].copy_from_slice(&(HEADER_SIZE as u16).to_le_bytes());
    bytes[8..12].copy_from_slice(&(PAYLOAD_SIZE as u32).to_le_bytes());

    let payload = &mut bytes[HEADER_SIZE..];
    payload[0..8].copy_from_slice(&state.tick.to_le_bytes());
    payload[8..12].copy_from_slice(&state.rng_state.to_le_bytes());
    payload[12] = state.mode as u8;
    payload[13] = state.pause_return_mode as u8;
    payload[14] = state.lives;
    payload[15] = state.flags;
    payload[16..20].copy_from_slice(&state.score.to_le_bytes());
    payload[20..22].copy_from_slice(&state.wave.to_le_bytes());
    payload[22..24].copy_from_slice(&state.combat.combo.to_le_bytes());
    payload[24..26].copy_from_slice(&state.combat.combo_timer.to_le_bytes());
    payload[26..28].copy_from_slice(&state.combat.fire_cooldown.to_le_bytes());
    payload[28..30].copy_from_slice(&state.combat.burst_cooldown.to_le_bytes());
    payload[30..32].copy_from_slice(&state.combat.burst_charge.to_le_bytes());
    payload[32..36].copy_from_slice(&state.arena.wave_tick.to_le_bytes());
    payload[36..40].copy_from_slice(&state.arena.radius.to_le_bytes());
    payload[40..44].copy_from_slice(&state.arena.shrink_rate.to_le_bytes());
    encode_skiff(&state.skiff, &mut payload[SKIFF_OFFSET..SKIFF_OFFSET + 32]);
    let checksum = crc32(payload);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn decode(bytes: &[u8]) -> Option<GameState> {
    if bytes.len() != SAVE_SIZE
        || &bytes[..4] != b"MDR3"
        || u16::from_le_bytes(bytes[4..6].try_into().ok()?) != 1
        || u16::from_le_bytes(bytes[6..8].try_into().ok()?) as usize != HEADER_SIZE
        || u32::from_le_bytes(bytes[8..12].try_into().ok()?) as usize != PAYLOAD_SIZE
    {
        return None;
    }
    let payload = &bytes[HEADER_SIZE..];
    if u32::from_le_bytes(bytes[12..16].try_into().ok()?) != crc32(payload)
        || payload[12] > MODE_MAX
        || payload[13] > MODE_MAX
        || payload[8..12] == [0; 4]
        || payload[76..96].iter().any(|&byte| byte != 0)
    {
        return None;
    }
    let state = GameState {
        tick: u64::from_le_bytes(payload[0..8].try_into().ok()?),
        rng_state: u32::from_le_bytes(payload[8..12].try_into().ok()?),
        mode: decode_mode(payload[12])?,
        pause_return_mode: decode_mode(payload[13])?,
        lives: payload[14],
        flags: payload[15],
        score: u32::from_le_bytes(payload[16..20].try_into().ok()?),
        wave: u16::from_le_bytes(payload[20..22].try_into().ok()?),
        combat: crate::gameplay::CombatState {
            combo: u16::from_le_bytes(payload[22..24].try_into().ok()?),
            combo_timer: u16::from_le_bytes(payload[24..26].try_into().ok()?),
            fire_cooldown: u16::from_le_bytes(payload[26..28].try_into().ok()?),
            burst_cooldown: u16::from_le_bytes(payload[28..30].try_into().ok()?),
            burst_charge: u16::from_le_bytes(payload[30..32].try_into().ok()?),
        },
        arena: crate::gameplay::ArenaState {
            wave_tick: u32::from_le_bytes(payload[32..36].try_into().ok()?),
            radius: i32::from_le_bytes(payload[36..40].try_into().ok()?),
            shrink_rate: i32::from_le_bytes(payload[40..44].try_into().ok()?),
        },
        skiff: decode_skiff(&payload[SKIFF_OFFSET..SKIFF_OFFSET + 32])?,
    };
    if state.wave == 0 || state.lives > 3 || payload[96..].iter().any(|&byte| byte != 0) {
        return None;
    }
    Some(state)
}

fn encode_skiff(skiff: &Skiff, bytes: &mut [u8]) {
    bytes[0..4].copy_from_slice(&skiff.x.to_le_bytes());
    bytes[4..8].copy_from_slice(&skiff.y.to_le_bytes());
    bytes[8..12].copy_from_slice(&skiff.vx.to_le_bytes());
    bytes[12..16].copy_from_slice(&skiff.vy.to_le_bytes());
    bytes[16..18].copy_from_slice(&skiff.heading.to_le_bytes());
    bytes[18..20].copy_from_slice(&skiff.immunity.to_le_bytes());
    bytes[20..22].copy_from_slice(&skiff.respawn.to_le_bytes());
    bytes[22..24].copy_from_slice(&skiff.hit_stop.to_le_bytes());
    bytes[24..26].copy_from_slice(&skiff.buffered_fire.to_le_bytes());
    bytes[26..28].copy_from_slice(&skiff.buffered_burst.to_le_bytes());
    bytes[28..30].copy_from_slice(&skiff.held_buttons.to_le_bytes());
}

fn decode_skiff(bytes: &[u8]) -> Option<Skiff> {
    if bytes[30..32] != [0; 2] {
        return None;
    }
    Some(Skiff {
        x: i32::from_le_bytes(bytes[0..4].try_into().ok()?),
        y: i32::from_le_bytes(bytes[4..8].try_into().ok()?),
        vx: i32::from_le_bytes(bytes[8..12].try_into().ok()?),
        vy: i32::from_le_bytes(bytes[12..16].try_into().ok()?),
        heading: u16::from_le_bytes(bytes[16..18].try_into().ok()?),
        immunity: u16::from_le_bytes(bytes[18..20].try_into().ok()?),
        respawn: u16::from_le_bytes(bytes[20..22].try_into().ok()?),
        hit_stop: u16::from_le_bytes(bytes[22..24].try_into().ok()?),
        buffered_fire: u16::from_le_bytes(bytes[24..26].try_into().ok()?),
        buffered_burst: u16::from_le_bytes(bytes[26..28].try_into().ok()?),
        held_buttons: u16::from_le_bytes(bytes[28..30].try_into().ok()?),
    })
}

fn decode_mode(value: u8) -> Option<GameMode> {
    match value {
        0 => Some(GameMode::Attract),
        1 => Some(GameMode::Playing),
        2 => Some(GameMode::Paused),
        3 => Some(GameMode::StageClear),
        4 => Some(GameMode::GameOver),
        _ => None,
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    !crc
}
