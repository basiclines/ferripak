use crate::gameplay::{GameEvent, GameEventKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub frequency_hz: u16,
    pub duration_ms: u16,
}

pub fn cues(events: &[GameEvent]) -> Vec<Cue> {
    events
        .iter()
        .filter_map(|event| match event.kind {
            GameEventKind::Hop => Some(Cue {
                frequency_hz: 180,
                duration_ms: 70,
            }),
            GameEventKind::Paused | GameEventKind::Resumed => Some(Cue {
                frequency_hz: 330,
                duration_ms: 60,
            }),
            _ => None,
        })
        .collect()
}
