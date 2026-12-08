use super::{
    entities::Direction,
    save::{SaveError, read_i16, read_u16, read_u32, write_i16, write_u16, write_u32},
    state::{CourierHistory, HistoryRecord, RunHistory, WorldHistory},
};

pub(super) fn encode_history(record: HistoryRecord, bytes: &mut [u8]) {
    write_u32(bytes, 0, record.tick);
    write_i16(bytes, 4, record.courier.current_q8.0);
    write_i16(bytes, 6, record.courier.current_q8.1);
    write_i16(bytes, 8, record.courier.hop_from_q8.0);
    write_i16(bytes, 10, record.courier.hop_from_q8.1);
    write_i16(bytes, 12, record.courier.hop_to_q8.0);
    write_i16(bytes, 14, record.courier.hop_to_q8.1);
    bytes[16] = record.courier.hop_elapsed;
    bytes[17] = (record.courier.player_flags & 0x07) | ((record.courier.lethal_grace & 0x07) << 3);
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
    bytes[62] = record.courier.pending.map_or(0, Direction::save_code) as u8;
    bytes[63] = record.courier.pending_age;
}

pub(super) fn decode_history(bytes: &[u8]) -> Result<HistoryRecord, SaveError> {
    let pending_code = bytes[62] as i8;
    let pending = Direction::from_save_code(pending_code);
    let lethal_grace = (bytes[17] >> 3) & 0x07;
    if bytes[17] & !0x3f != 0
        || bytes[16] > 10
        || bytes[63] > 8
        || lethal_grace > 6
        || (pending_code != 0 && pending.is_none())
        || pending.is_some() != (bytes[63] != 0)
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
            player_flags: bytes[17] & 0x07,
            pending,
            pending_age: bytes[63],
            lethal_grace,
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
