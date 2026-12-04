use crate::gameplay::{GameEvent, GameEventKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundCue {
    pub start_hz: f32,
    pub end_hz: f32,
    pub duration_seconds: f32,
    pub gain: f32,
}

pub fn cue_for(event: GameEvent) -> Option<SoundCue> {
    match event.kind {
        GameEventKind::TickAdvanced => None,
        _ => None,
    }
}
