#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    RunStart,
    DewLight,
    RibbonDeploy,
    GateCharge,
    NearMiss,
    Hit,
    WaveClear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundRequest {
    pub cue: SoundCue,
    pub start_hz: f32,
    pub end_hz: f32,
    pub duration_ms: u16,
    pub volume: f32,
}
