use crate::gameplay::GameEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Menu,
    Thrust,
    Pulse,
    Impact,
    Core,
    Burst,
    Warning,
    Clear,
    Loss,
    Quality,
}

pub fn cue_for(event: GameEvent) -> Cue {
    match event {
        GameEvent::Menu => Cue::Menu,
        GameEvent::Thrust => Cue::Thrust,
        GameEvent::PulseFired => Cue::Pulse,
        GameEvent::MeteorHit => Cue::Impact,
        GameEvent::CoreReveal => Cue::Core,
        GameEvent::GravityBurst => Cue::Burst,
        GameEvent::BoundaryWarning => Cue::Warning,
        GameEvent::WaveClear => Cue::Clear,
        GameEvent::ShipLoss => Cue::Loss,
        GameEvent::QualityChanged => Cue::Quality,
    }
}
