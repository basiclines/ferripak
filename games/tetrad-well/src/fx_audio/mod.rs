pub mod camera;
pub mod synth;

use camera::{CameraMode, CameraPose, CameraRig};
use ferripak::CameraMode as CoreCameraMode;
use synth::{CueBatch, Synthesizer};

use crate::gameplay::{GameSnapshot, entities::GameMode};

pub struct FxAudio {
    camera: CameraRig,
    synth: Synthesizer,
}

impl FxAudio {
    pub fn new() -> Self {
        Self {
            camera: CameraRig::new(),
            synth: Synthesizer::default(),
        }
    }

    pub fn update(
        &mut self,
        events: u16,
        snapshot: &GameSnapshot,
        buttons: u16,
        reduced_motion: bool,
        core_mode: Option<CoreCameraMode>,
    ) -> CueBatch {
        self.camera
            .update(snapshot, events, buttons, core_mode, reduced_motion);
        self.synth
            .update(events, snapshot.combo, snapshot.mode == GameMode::Paused)
    }

    pub fn camera_mode(&self) -> CameraMode {
        self.camera.mode()
    }

    pub fn camera_pose(&self) -> CameraPose {
        self.camera.pose()
    }
}

pub fn play_batch(batch: &CueBatch) {
    for cue in batch.iter() {
        cue.play();
    }
}

impl Default for FxAudio {
    fn default() -> Self {
        Self::new()
    }
}
