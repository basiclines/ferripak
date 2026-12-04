use crate::gameplay::rules::{
    GameEvent, GameEventKind, INPUT_BUFFER_TICKS, InputFrame, PHASE_COOLDOWN_TICKS, event,
};
use crate::gameplay::state::{GameSnapshot, Polarity};

const PHASE_BUFFER_TOGGLE: u8 = 1;
const PHASE_BUFFER_SOLAR: u8 = 2;
const PHASE_BUFFER_VOID: u8 = 3;
pub(super) const MAX_PHASE_BUFFER_TICKS: u8 = PHASE_BUFFER_VOID * INPUT_BUFFER_TICKS;

pub(super) fn buffer_transition_inputs(snapshot: &mut GameSnapshot, input: InputFrame) {
    if input.fire || input.confirm {
        snapshot.player.launch_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.player.launch_buffer = snapshot.player.launch_buffer.saturating_sub(1);
    }
    if input.beam {
        snapshot.player.beam_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.player.beam_buffer = snapshot.player.beam_buffer.saturating_sub(1);
    }
    update_phase_buffer(snapshot, input);
}

pub(super) fn buffered_input(input: InputFrame) -> InputFrame {
    InputFrame {
        fire: input.fire,
        phase_toggle: false,
        select_void: false,
        select_solar: false,
        beam: false,
        ..input
    }
}

pub(super) fn update_input_buffers(snapshot: &mut GameSnapshot, input: InputFrame) {
    if input.fire {
        snapshot.player.launch_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.player.launch_buffer = snapshot.player.launch_buffer.saturating_sub(1);
    }
    if input.beam {
        snapshot.player.beam_buffer = INPUT_BUFFER_TICKS;
    } else {
        snapshot.player.beam_buffer = snapshot.player.beam_buffer.saturating_sub(1);
    }
    update_phase_buffer(snapshot, input);
}

fn update_phase_buffer(snapshot: &mut GameSnapshot, input: InputFrame) {
    snapshot.player.phase_buffer = if input.phase_toggle {
        PHASE_BUFFER_TOGGLE * INPUT_BUFFER_TICKS
    } else if input.select_solar {
        PHASE_BUFFER_SOLAR * INPUT_BUFFER_TICKS
    } else if input.select_void {
        PHASE_BUFFER_VOID * INPUT_BUFFER_TICKS
    } else {
        decay_phase_buffer(snapshot.player.phase_buffer)
    };
}

fn decay_phase_buffer(buffer: u8) -> u8 {
    if buffer == 0 || (buffer - 1) % INPUT_BUFFER_TICKS == 0 {
        0
    } else {
        buffer - 1
    }
}

pub(super) fn apply_phase_input(
    snapshot: &mut GameSnapshot,
    input: InputFrame,
    events: &mut Vec<GameEvent>,
) {
    let pending = if input.phase_toggle {
        PHASE_BUFFER_TOGGLE
    } else if input.select_solar {
        PHASE_BUFFER_SOLAR
    } else if input.select_void {
        PHASE_BUFFER_VOID
    } else if snapshot.player.phase_buffer > 0 {
        (snapshot.player.phase_buffer - 1) / INPUT_BUFFER_TICKS + 1
    } else {
        0
    };
    if pending == 0 || snapshot.player.phase_cooldown > 0 {
        return;
    }
    let target = match pending {
        PHASE_BUFFER_TOGGLE => snapshot.player.polarity.opposite(),
        PHASE_BUFFER_SOLAR => Polarity::Solar,
        PHASE_BUFFER_VOID => Polarity::Void,
        _ => return,
    };
    snapshot.player.phase_buffer = 0;
    if snapshot.player.polarity != target {
        snapshot.player.polarity = target;
        snapshot.player.phase_cooldown = PHASE_COOLDOWN_TICKS;
        events.push(event(
            snapshot,
            GameEventKind::PhaseChanged,
            target.to_byte() as u32,
        ));
    }
}
