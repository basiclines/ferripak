use super::super::{
    entities::{self, Direction, Hunter, HunterBehavior, PhaseGate, Position, Ribbon},
    physics::WARDEN_RECOIL_TICKS,
    stages::{self, Board, DEW_LIGHTS_PER_WAVE, MAX_HUNTERS, WAVE_TICKS, WaveSeed},
    state::{CameraMode, GameMode, GameState},
};
use super::{
    INTERMISSION_TIMER_BASE, LONG_PATTERN, PAYLOAD_SIZE, SaveError, VALID_BUTTON_MASK,
    decode_payload, read_i32, read_u32, read_u64,
};

pub(super) fn decode_state(bytes: &[u8]) -> Result<GameState, SaveError> {
    let payload = decode_payload(bytes)?;
    validate_reserved(&payload)?;
    let mut state = GameState::new();
    let flags = decode_core(&payload, &mut state)?;
    decode_entities(&payload, &mut state, flags)?;
    Ok(state)
}

fn decode_core(payload: &[u8; PAYLOAD_SIZE], state: &mut GameState) -> Result<u8, SaveError> {
    let mode = GameMode::from_byte(payload[0]).ok_or(SaveError::InvalidEnum)?;
    let camera_mode = CameraMode::from_byte(payload[1]).ok_or(SaveError::InvalidEnum)?;
    let flags = payload[7];
    if flags & !0b111 != 0 {
        return Err(SaveError::InvalidFlags);
    }

    let stage = payload[2];
    let wave = payload[3];
    let hearts = payload[4];
    let combo = payload[5];
    let ribbon_charges = payload[6];
    let player_position = Position::new(read_i32(payload, 8), read_i32(payload, 12));
    let buffered_direction = match payload[16] {
        0xff => None,
        value => Some(Direction::from_byte(value).ok_or(SaveError::InvalidEnum)?),
    };
    let player_heading = Direction::from_byte(payload[18]).ok_or(SaveError::InvalidEnum)?;
    let collision_grace = payload[19];
    let collected_mask = read_u64(payload, 40);
    let stage_seed = read_u32(payload, 112);
    let wave_seed = read_u32(payload, 116);
    let expected_stage_seed = stages::stage_seed(stages::BASE_SEED, stage).0;
    let expected_wave_seed = stages::wave_seed(stages::StageSeed(expected_stage_seed), wave).0;

    if stage == 0
        || wave == 0
        || wave > 3
        || hearts > 3
        || (mode != GameMode::GameOver && mode != GameMode::Title && hearts == 0)
        || combo == 0
        || combo > 4
        || ribbon_charges > 3
        || payload[17] > 12
        || (buffered_direction.is_none() && payload[17] != 0)
        || collision_grace > 90
        || read_u32(payload, 32) > WAVE_TICKS
        || read_u32(payload, 36) == 0
        || collected_mask >> DEW_LIGHTS_PER_WAVE != 0
        || stage_seed != expected_stage_seed
        || wave_seed != expected_wave_seed
    {
        return Err(SaveError::InvalidState);
    }

    let board = Board::generated(WaveSeed(wave_seed));
    if !valid_position(&board, player_position) {
        return Err(SaveError::InvalidState);
    }

    state.run.mode = mode;
    state.run.camera_mode = camera_mode;
    state.run.stage = stage;
    state.run.wave = wave;
    state.timing.elapsed_ticks = read_u32(payload, 28);
    state.run.score = read_u32(payload, 20);
    state.run.best_score = read_u32(payload, 24);
    state.run.furthest_stage = stage;
    state.player.hearts = hearts;
    state.objectives.combo = combo;
    state.objectives.ribbon_charges = ribbon_charges;
    state.objectives.collected_mask = collected_mask;
    state.player.position = player_position;
    state.player.heading = player_heading;
    state.input.buffered_direction = buffered_direction;
    state.input.buffer_age = payload[17];
    state.player.collision_grace = collision_grace;
    state.timing.wave_ticks_remaining = read_u32(payload, 32);
    state.world.stage_seed = stage_seed;
    state.world.wave_seed = wave_seed;
    state.world.rng_state = read_u32(payload, 36);
    state.world.board = board;
    Ok(flags)
}

fn decode_entities(
    payload: &[u8; PAYLOAD_SIZE],
    state: &mut GameState,
    flags: u8,
) -> Result<(), SaveError> {
    let hunter_count = if state.run.stage % 3 == 0 && state.run.wave == 3 {
        MAX_HUNTERS as u8
    } else {
        stages::hunter_count(state.run.stage) as u8
    };
    let mut hunters = [Hunter::default(); MAX_HUNTERS];
    for (index, hunter) in hunters.iter_mut().enumerate() {
        let offset = 52 + index * 10;
        let position = Position::new(read_i32(payload, offset), read_i32(payload, offset + 4));
        let behavior =
            HunterBehavior::from_byte(payload[offset + 8]).ok_or(SaveError::InvalidEnum)?;
        let decision_timer = payload[offset + 9];
        let warden_recoil = flags & 4 != 0
            && index + 1 == MAX_HUNTERS
            && decision_timer & entities::WARDEN_RECOIL_FLAG != 0;
        let recoil_ticks = decision_timer & !entities::WARDEN_RECOIL_FLAG;
        if !valid_position(&state.world.board, position)
            || (decision_timer > 90 && !warden_recoil)
            || (warden_recoil && !(1..=WARDEN_RECOIL_TICKS).contains(&recoil_ticks))
        {
            return Err(SaveError::InvalidState);
        }
        *hunter = Hunter {
            position,
            behavior,
            decision_timer,
        };
    }

    let gate_charges: [u8; 4] = payload[48..52].try_into().unwrap();
    if gate_charges.iter().any(|charge| *charge > 3) {
        return Err(SaveError::InvalidState);
    }
    let ribbon = decode_ribbon(payload, flags, &state.world.board)?;
    let warden_plates = payload[106];
    let warden_phase = payload[107];
    let warden_phase_timer = u16::from_le_bytes([payload[120], payload[121]]);
    validate_warden(
        state.run.stage,
        state.run.wave,
        flags,
        warden_plates,
        warden_phase,
        warden_phase_timer,
    )?;
    let held_mask = u16::from_le_bytes([payload[108], payload[109]]);
    if held_mask & !VALID_BUTTON_MASK != 0 {
        return Err(SaveError::InvalidState);
    }

    let timer = u16::from_le_bytes([payload[110], payload[111]]);
    let resume_mode = if state.run.mode == GameMode::Paused {
        if flags & 1 == 0 {
            GameMode::Playing
        } else {
            GameMode::StageClear
        }
    } else {
        GameMode::Playing
    };
    let gate_open = matches!(state.run.mode, GameMode::StageClear)
        || (state.run.mode == GameMode::Paused && resume_mode == GameMode::StageClear)
        || (state.run.mode == GameMode::Paused
            && resume_mode == GameMode::Playing
            && timer >= INTERMISSION_TIMER_BASE)
        || (state.run.mode == GameMode::Playing && timer >= INTERMISSION_TIMER_BASE)
        || (state.run.mode == GameMode::Attract && timer == INTERMISSION_TIMER_BASE);
    validate_mode(state.run.mode, resume_mode, timer, gate_open, flags)?;

    state.run.resume_mode = resume_mode;
    state.objectives.ribbon_pattern_long = held_mask & LONG_PATTERN != 0;
    state.objectives.gate_position = stages::gate_position(WaveSeed(state.world.wave_seed));
    state.objectives.gate = PhaseGate {
        position: state.objectives.gate_position,
        charge: gate_charges[0],
        open: gate_open,
    };
    state.objectives.gate_charges = gate_charges;
    let light_positions = stages::light_positions(WaveSeed(state.world.wave_seed));
    let collected_mask = state.objectives.collected_mask;
    state.objectives.lights = core::array::from_fn(|index| entities::DewLight {
        position: light_positions[index],
        collected: collected_mask & (1_u64 << index) != 0,
    });
    state.enemies.hunters = hunters;
    state.enemies.hunter_count = hunter_count;
    state.objectives.ribbon = ribbon;
    state.enemies.warden_plates = warden_plates;
    state.enemies.warden_phase = warden_phase;
    state.enemies.warden_phase_timer = warden_phase_timer;
    state.input.held_mask = held_mask;
    state.timing.mode_timer = timer;
    Ok(())
}

fn decode_ribbon(
    payload: &[u8; PAYLOAD_SIZE],
    flags: u8,
    board: &Board,
) -> Result<Option<Ribbon>, SaveError> {
    if payload[105] != 0 {
        return Err(SaveError::InvalidReserved);
    }
    if flags & 2 == 0 {
        if payload[92..105].iter().any(|byte| *byte != 0) {
            return Err(SaveError::InvalidState);
        }
        return Ok(None);
    }
    let origin = Position::new(read_i32(payload, 92), read_i32(payload, 96));
    let heading = Direction::from_byte(payload[100]).ok_or(SaveError::InvalidEnum)?;
    let length = payload[101];
    let ticks_remaining = u16::from_le_bytes([payload[102], payload[103]]);
    let gate_id = payload[104];
    if !valid_position(board, origin)
        || !matches!(length, 2 | 4)
        || ticks_remaining == 0
        || ticks_remaining > 150
        || gate_id != 0
    {
        return Err(SaveError::InvalidState);
    }
    Ok(Some(Ribbon {
        origin,
        heading,
        length,
        ticks_remaining,
        gate_id,
    }))
}

fn validate_warden(
    stage: u8,
    wave: u8,
    flags: u8,
    plates: u8,
    phase: u8,
    timer: u16,
) -> Result<(), SaveError> {
    let active = flags & 4 != 0;
    let warden_wave = stage % 3 == 0 && wave == 3;
    if active != (plates > 0)
        || (active && (!warden_wave || plates > 3 || phase > 1 || timer >= 75))
        || (!active && (phase != 0 || timer != 0))
    {
        return Err(SaveError::InvalidState);
    }
    Ok(())
}

fn validate_mode(
    mode: GameMode,
    resume_mode: GameMode,
    timer: u16,
    gate_open: bool,
    flags: u8,
) -> Result<(), SaveError> {
    let valid_timer = match mode {
        GameMode::Title => timer < 900,
        GameMode::Attract => timer == 0 || timer == INTERMISSION_TIMER_BASE,
        GameMode::Playing => {
            if gate_open {
                (INTERMISSION_TIMER_BASE + 1..=INTERMISSION_TIMER_BASE + 90).contains(&timer)
            } else {
                timer <= 120
            }
        }
        GameMode::StageClear => (1..=180).contains(&timer),
        GameMode::Paused => match resume_mode {
            GameMode::StageClear => (1..=180).contains(&timer),
            _ if gate_open => {
                (INTERMISSION_TIMER_BASE + 1..=INTERMISSION_TIMER_BASE + 90).contains(&timer)
            }
            _ => timer <= 120,
        },
        GameMode::GameOver => timer == 0,
    };
    let paused_flag_valid = mode == GameMode::Paused || flags & 1 == 0;
    if !valid_timer || !paused_flag_valid {
        return Err(SaveError::InvalidState);
    }
    Ok(())
}

fn valid_position(board: &Board, position: Position) -> bool {
    let max_x = (stages::BOARD_COLUMNS as i32 - 1) * entities::UNITS_PER_TILE;
    let max_y = (stages::BOARD_ROWS as i32 - 1) * entities::UNITS_PER_TILE;
    if position.x < 0 || position.y < 0 || position.x > max_x || position.y > max_y {
        return false;
    }
    let (x, y) = stages::nearest_tile(position).tile_xy();
    x >= 0
        && y >= 0
        && x < stages::BOARD_COLUMNS as i32
        && y < stages::BOARD_ROWS as i32
        && !board.is_wall(x, y)
}

fn validate_reserved(payload: &[u8; PAYLOAD_SIZE]) -> Result<(), SaveError> {
    if payload[122..].iter().any(|byte| *byte != 0) {
        Err(SaveError::InvalidReserved)
    } else {
        Ok(())
    }
}
