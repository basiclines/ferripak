use crate::gameplay::entities::{GravityCore, Meteor, MeteorSize, Shot, Skiff};
use crate::gameplay::physics::{CORE_LIFETIME, SHOT_LIFETIME};
use crate::gameplay::state::{
    ArenaState, BotMode, BotState, CORE_CAPACITY, CombatState, EntityPools, GameMode, GameState,
    METEOR_CAPACITY, SHOT_CAPACITY,
};
use crate::gameplay::tuning::{
    ARENA_RADIUS_MINIMUM, ARENA_RADIUS_START, ARENA_SHRINK_RATE, GAME_OVER_RESET_HOLD_TICKS,
    GRAVITY_BURST_CHARGE_CAP, GRAVITY_BURST_LIFETIME_TICKS, GRAVITY_BURST_RADIUS,
    GRAVITY_CORE_RADIUS,
};

pub const SAVE_SIZE: usize = 8_208;
pub const HIGH_SCORE_SIZE: usize = 8;
const HEADER_SIZE: usize = 16;
const PAYLOAD_SIZE: usize = 8_192;
const METEOR_OFFSET: usize = 96;
const SHOT_OFFSET: usize = METEOR_OFFSET + METEOR_CAPACITY * 32;
const CORE_OFFSET: usize = SHOT_OFFSET + SHOT_CAPACITY * 24;
const PADDING_OFFSET: usize = CORE_OFFSET + CORE_CAPACITY * 24;
const SKIFF_OFFSET: usize = 44;
const BOT_OFFSET: usize = 76;
const SAVE_VERSION: u16 = 1;
const FLAG_ARENA_WARNED: u8 = 1;

pub fn encode(state: &GameState) -> [u8; SAVE_SIZE] {
    let mut bytes = [0; SAVE_SIZE];
    bytes[..4].copy_from_slice(b"MDR3");
    bytes[4..6].copy_from_slice(&SAVE_VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(HEADER_SIZE as u16).to_le_bytes());
    bytes[8..12].copy_from_slice(&(PAYLOAD_SIZE as u32).to_le_bytes());
    let payload = &mut bytes[HEADER_SIZE..];
    encode_header_state(state, payload);
    encode_skiff(&state.skiff, &mut payload[SKIFF_OFFSET..SKIFF_OFFSET + 32]);
    encode_bot(state, &mut payload[BOT_OFFSET..96]);
    for (index, meteor) in state.entities.meteors.iter().enumerate() {
        encode_meteor(
            meteor,
            &mut payload[METEOR_OFFSET + index * 32..METEOR_OFFSET + (index + 1) * 32],
        );
    }
    for (index, shot) in state.entities.shots.iter().enumerate() {
        encode_shot(
            shot,
            &mut payload[SHOT_OFFSET + index * 24..SHOT_OFFSET + (index + 1) * 24],
        );
    }
    for (index, core) in state.entities.cores.iter().enumerate() {
        encode_core(
            core,
            &mut payload[CORE_OFFSET + index * 24..CORE_OFFSET + (index + 1) * 24],
        );
    }
    let checksum = crc32(payload);
    bytes[12..16].copy_from_slice(&checksum.to_le_bytes());
    bytes
}

pub fn decode(bytes: &[u8]) -> Option<GameState> {
    if bytes.len() != SAVE_SIZE
        || &bytes[..4] != b"MDR3"
        || read_u16(bytes, 4)? != SAVE_VERSION
        || usize::from(read_u16(bytes, 6)?) != HEADER_SIZE
        || usize::try_from(read_u32(bytes, 8)?).ok()? != PAYLOAD_SIZE
    {
        return None;
    }
    let payload = &bytes[HEADER_SIZE..];
    if read_u32(bytes, 12)? != crc32(payload) {
        return None;
    }
    let mut state = decode_header_state(payload)?;
    state.skiff = decode_skiff(&payload[SKIFF_OFFSET..SKIFF_OFFSET + 32])?;
    decode_bot(&payload[BOT_OFFSET..96], &mut state)?;
    for (index, slot) in state.entities.meteors.iter_mut().enumerate() {
        *slot =
            decode_meteor(&payload[METEOR_OFFSET + index * 32..METEOR_OFFSET + (index + 1) * 32])?;
    }
    for (index, slot) in state.entities.shots.iter_mut().enumerate() {
        *slot = decode_shot(&payload[SHOT_OFFSET + index * 24..SHOT_OFFSET + (index + 1) * 24])?;
    }
    for (index, slot) in state.entities.cores.iter_mut().enumerate() {
        *slot = decode_core(&payload[CORE_OFFSET + index * 24..CORE_OFFSET + (index + 1) * 24])?;
    }
    validate_state(&state, payload)?;
    Some(state)
}

pub fn encode_high_score(score: u32) -> [u8; HIGH_SCORE_SIZE] {
    let mut bytes = [0; HIGH_SCORE_SIZE];
    bytes[..4].copy_from_slice(b"MHS1");
    bytes[4..].copy_from_slice(&score.to_le_bytes());
    bytes
}

pub fn decode_high_score(bytes: &[u8]) -> Option<u32> {
    if bytes.len() != HIGH_SCORE_SIZE || &bytes[..4] != b"MHS1" {
        return None;
    }
    read_u32(bytes, 4)
}

fn encode_header_state(state: &GameState, payload: &mut [u8]) {
    payload[0..8].copy_from_slice(&state.tick.to_le_bytes());
    payload[8..12].copy_from_slice(&state.rng_state.to_le_bytes());
    payload[12] = state.mode as u8;
    payload[13] = state.pause_return_mode as u8;
    payload[14] = state.lives;
    payload[15] = (state.flags & !FLAG_ARENA_WARNED)
        | if state.arena.warned {
            FLAG_ARENA_WARNED
        } else {
            0
        };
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
}

fn decode_header_state(payload: &[u8]) -> Option<GameState> {
    let mode = decode_mode(payload[12])?;
    let pause_return_mode = decode_mode(payload[13])?;
    let flags = payload[15];
    if payload[8..12] == [0; 4] || flags & !FLAG_ARENA_WARNED != 0 {
        return None;
    }
    let state = GameState {
        tick: u64::from_le_bytes(payload[0..8].try_into().ok()?),
        rng_state: read_u32(payload, 8)?,
        next_entity_id: 1,
        mode,
        pause_return_mode,
        lives: payload[14],
        flags: flags & !FLAG_ARENA_WARNED,
        score: read_u32(payload, 16)?,
        wave: read_u16(payload, 20)?,
        combat: CombatState {
            combo: read_u16(payload, 22)?,
            combo_timer: read_u16(payload, 24)?,
            fire_cooldown: read_u16(payload, 26)?,
            burst_cooldown: read_u16(payload, 28)?,
            burst_charge: read_u16(payload, 30)?,
        },
        arena: ArenaState {
            wave_tick: read_u32(payload, 32)?,
            radius: i32::from_le_bytes(payload[36..40].try_into().ok()?),
            shrink_rate: i32::from_le_bytes(payload[40..44].try_into().ok()?),
            warned: flags & FLAG_ARENA_WARNED != 0,
        },
        skiff: Skiff::default(),
        bot: BotState::default(),
        entities: EntityPools::default(),
    };
    if state.wave == 0
        || state.lives > 3
        || !(1..=4).contains(&state.combat.combo)
        || state.combat.burst_charge > GRAVITY_BURST_CHARGE_CAP
        || !(ARENA_RADIUS_MINIMUM..=ARENA_RADIUS_START).contains(&state.arena.radius)
        || state.arena.shrink_rate != ARENA_SHRINK_RATE
        || (mode == GameMode::Paused && pause_return_mode == GameMode::Paused)
    {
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
        heading: read_u16(bytes, 16)?,
        immunity: read_u16(bytes, 18)?,
        respawn: read_u16(bytes, 20)?,
        hit_stop: read_u16(bytes, 22)?,
        buffered_fire: read_u16(bytes, 24)?,
        buffered_burst: read_u16(bytes, 26)?,
        held_buttons: read_u16(bytes, 28)?,
    })
}

fn encode_bot(state: &GameState, bytes: &mut [u8]) {
    bytes[0] = state.bot.mode as u8;
    bytes[1..5].copy_from_slice(&state.bot.decision_timer.to_le_bytes());
    bytes[5..9].copy_from_slice(&state.next_entity_id.to_le_bytes());
}

fn decode_bot(bytes: &[u8], state: &mut GameState) -> Option<()> {
    state.bot.mode = match bytes[0] {
        0 => BotMode::Off,
        1 => BotMode::Attract,
        2 => BotMode::QualityAssurance,
        _ => return None,
    };
    state.bot.decision_timer = u32::from_le_bytes(bytes[1..5].try_into().ok()?);
    state.next_entity_id = read_u32(bytes, 5)?;
    if bytes[9..].iter().any(|&value| value != 0)
        || state.next_entity_id == 0
        || state.bot.decision_timer > GAME_OVER_RESET_HOLD_TICKS
    {
        return None;
    }
    Some(())
}

fn encode_meteor(meteor: &Meteor, bytes: &mut [u8]) {
    if !meteor.active {
        return;
    }
    bytes[0] = 1;
    bytes[1] = meteor.size as u8;
    bytes[2] = u8::from(meteor.has_core) | (u8::from(meteor.anchor) << 1);
    bytes[4..8].copy_from_slice(&meteor.id.to_le_bytes());
    bytes[8..12].copy_from_slice(&meteor.x.to_le_bytes());
    bytes[12..16].copy_from_slice(&meteor.y.to_le_bytes());
    bytes[16..20].copy_from_slice(&meteor.vx.to_le_bytes());
    bytes[20..24].copy_from_slice(&meteor.vy.to_le_bytes());
    bytes[24..26].copy_from_slice(&meteor.heading.to_le_bytes());
    bytes[26..28].copy_from_slice(&meteor.spin.to_le_bytes());
    bytes[28..30].copy_from_slice(&meteor.integrity.to_le_bytes());
    bytes[30..32].copy_from_slice(&meteor.age.to_le_bytes());
}

fn decode_meteor(bytes: &[u8]) -> Option<Meteor> {
    if bytes[0] == 0 {
        return (bytes == [0; 32]).then_some(Meteor::default());
    }
    if bytes[0] != 1 || bytes[3] != 0 || bytes[2] & !3 != 0 {
        return None;
    }
    let size = match bytes[1] {
        0 => MeteorSize::Large,
        1 => MeteorSize::Medium,
        2 => MeteorSize::Small,
        _ => return None,
    };
    let meteor = Meteor {
        active: true,
        size,
        has_core: bytes[2] & 1 != 0,
        anchor: bytes[2] & 2 != 0,
        id: read_u32(bytes, 4)?,
        x: read_i32(bytes, 8)?,
        y: read_i32(bytes, 12)?,
        vx: read_i32(bytes, 16)?,
        vy: read_i32(bytes, 20)?,
        heading: read_u16(bytes, 24)?,
        spin: i16::from_le_bytes(bytes[26..28].try_into().ok()?),
        integrity: read_u16(bytes, 28)?,
        age: read_u16(bytes, 30)?,
    };
    (meteor.id != 0 && meteor.integrity > 0).then_some(meteor)
}

fn encode_shot(shot: &Shot, bytes: &mut [u8]) {
    if !shot.active {
        return;
    }
    bytes[0] = 1;
    bytes[1] = (shot.age as u8) | (u8::from(shot.bent) << 7);
    bytes[4..8].copy_from_slice(&shot.id.to_le_bytes());
    bytes[8..12].copy_from_slice(&shot.x.to_le_bytes());
    bytes[12..16].copy_from_slice(&shot.y.to_le_bytes());
    bytes[16..20].copy_from_slice(&shot.vx.to_le_bytes());
    bytes[20..24].copy_from_slice(&shot.vy.to_le_bytes());
}

fn decode_shot(bytes: &[u8]) -> Option<Shot> {
    if bytes[0] == 0 {
        return (bytes == [0; 24]).then_some(Shot::default());
    }
    if bytes[0] != 1 || bytes[2..4] != [0; 2] {
        return None;
    }
    let shot = Shot {
        active: true,
        bent: bytes[1] & 0x80 != 0,
        id: read_u32(bytes, 4)?,
        x: read_i32(bytes, 8)?,
        y: read_i32(bytes, 12)?,
        vx: read_i32(bytes, 16)?,
        vy: read_i32(bytes, 20)?,
        age: u16::from(bytes[1] & 0x7f),
    };
    (shot.id != 0 && shot.age < SHOT_LIFETIME).then_some(shot)
}

fn encode_core(core: &GravityCore, bytes: &mut [u8]) {
    if !core.active {
        return;
    }
    bytes[0] = 1;
    bytes[1] = u8::from(core.burst);
    bytes[4..8].copy_from_slice(&core.id.to_le_bytes());
    bytes[8..12].copy_from_slice(&core.x.to_le_bytes());
    bytes[12..16].copy_from_slice(&core.y.to_le_bytes());
    bytes[16..18].copy_from_slice(&core.age.to_le_bytes());
    bytes[18..20].copy_from_slice(&core.lifetime.to_le_bytes());
    bytes[20..24].copy_from_slice(&core.radius.to_le_bytes());
}

fn decode_core(bytes: &[u8]) -> Option<GravityCore> {
    if bytes[0] == 0 {
        return (bytes == [0; 24]).then_some(GravityCore::default());
    }
    if bytes[0] != 1 || bytes[1] > 1 || bytes[2..4] != [0; 2] {
        return None;
    }
    let core = GravityCore {
        active: true,
        burst: bytes[1] != 0,
        id: read_u32(bytes, 4)?,
        x: read_i32(bytes, 8)?,
        y: read_i32(bytes, 12)?,
        age: read_u16(bytes, 16)?,
        lifetime: read_u16(bytes, 18)?,
        radius: read_i32(bytes, 20)?,
    };
    let expected_radius = if core.burst {
        GRAVITY_BURST_RADIUS
    } else {
        GRAVITY_CORE_RADIUS
    };
    let expected_lifetime = if core.burst {
        GRAVITY_BURST_LIFETIME_TICKS
    } else {
        CORE_LIFETIME
    };
    (core.id != 0
        && core.lifetime == expected_lifetime
        && core.age < core.lifetime
        && core.radius == expected_radius)
        .then_some(core)
}

fn validate_state(state: &GameState, payload: &[u8]) -> Option<()> {
    if payload[PADDING_OFFSET..].iter().any(|&byte| byte != 0) {
        return None;
    }
    let mut ids = Vec::new();
    ids.extend(
        state
            .entities
            .meteors
            .iter()
            .filter(|item| item.active)
            .map(|item| item.id),
    );
    ids.extend(
        state
            .entities
            .shots
            .iter()
            .filter(|item| item.active)
            .map(|item| item.id),
    );
    ids.extend(
        state
            .entities
            .cores
            .iter()
            .filter(|item| item.active)
            .map(|item| item.id),
    );
    ids.sort_unstable();
    if ids.windows(2).any(|pair| pair[0] == pair[1])
        || ids.last().is_some_and(|&id| id >= state.next_entity_id)
    {
        return None;
    }
    Some(())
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

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_i32(bytes: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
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
