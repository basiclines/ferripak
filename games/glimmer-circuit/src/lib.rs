pub mod fx_audio;
pub mod gameplay;
pub mod visuals;

#[cfg(target_arch = "wasm32")]
mod cartridge_input;

#[cfg(target_arch = "wasm32")]
mod cartridge {
    use super::{
        cartridge_input::{read_input, set_controller_labels},
        fx_audio::{
            FxAudio,
            camera::{self, CameraMode},
        },
        gameplay::{
            Gameplay,
            save::{self, PersistentRecord},
        },
        visuals::{QualityTier, Visuals},
    };
    use ferripak::Game;
    use ferripak::button::SELECT;
    use raylib::InitWindow;

    struct GlimmerCircuit {
        gameplay: Gameplay,
        visuals: Visuals,
        fx_audio: FxAudio,
        record: PersistentRecord,
        quality_tier: QualityTier,
        select_held: bool,
    }

    impl Game for GlimmerCircuit {
        const STATE_CAPACITY: usize = save::SAVE_SIZE;

        fn start() -> Self {
            InitWindow();
            camera::reset();
            set_controller_labels();
            let mut gameplay = Gameplay::new();
            let quality_tier = ferripak::quality()
                .map(QualityTier::from_core_quality)
                .unwrap_or(QualityTier::High);
            let mut record = [0; save::RECORD_SIZE];
            let copied = ferripak::save::read(&mut record);
            let record = if copied == save::RECORD_SIZE {
                match save::decode_record(&record) {
                    Ok(record) => record,
                    Err(_) if record.iter().all(|byte| *byte == 0) => PersistentRecord {
                        best_score: 0,
                        furthest_stage: 1,
                    },
                    Err(_) => {
                        ferripak::trace("Ignoring invalid Glimmer Circuit save RAM");
                        PersistentRecord {
                            best_score: 0,
                            furthest_stage: 1,
                        }
                    }
                }
            } else {
                PersistentRecord {
                    best_score: 0,
                    furthest_stage: 1,
                }
            };
            gameplay.state_mut().run.best_score = record.best_score;
            gameplay.state_mut().run.furthest_stage = record.furthest_stage;
            let mut visuals = Visuals::new();
            visuals.set_quality_tier(quality_tier);
            Self {
                gameplay,
                visuals,
                fx_audio: FxAudio::new(),
                record,
                quality_tier,
                select_held: false,
            }
        }

        fn update(&mut self) {
            let held = ferripak::buttons(0);
            self.sync_quality(held & SELECT != 0, ferripak::quality());
            let frame = self.gameplay.tick(read_input(held));
            self.persist_record();
            camera::prepare(
                &frame.snapshot,
                CameraMode::from(self.gameplay.state().run.camera_mode),
                false,
                &frame.events,
            );
            self.visuals.draw(&frame.snapshot);
            self.fx_audio.update(&frame.events);
        }

        fn reset(&mut self) -> bool {
            self.gameplay = Gameplay::new();
            camera::reset();
            self.gameplay.state_mut().run.best_score = self.record.best_score;
            self.gameplay.state_mut().run.furthest_stage = self.record.furthest_stage;
            true
        }

        fn save_state(&self) -> Option<Vec<u8>> {
            Some(self.gameplay.save_state().to_vec())
        }

        fn load_state(&mut self, data: &[u8]) -> bool {
            if self.gameplay.load_state(data).is_err() {
                return false;
            }
            camera::reset();
            let best_score = self
                .gameplay
                .state()
                .run
                .best_score
                .max(self.record.best_score);
            self.gameplay.state_mut().run.best_score = best_score;
            self.gameplay.state_mut().run.furthest_stage = self.record.furthest_stage;
            true
        }
    }

    impl GlimmerCircuit {
        fn sync_quality(&mut self, select_pressed: bool, core_quality: Option<ferripak::Quality>) {
            let core_override = core_quality.map(QualityTier::from_core_quality);
            self.quality_tier = super::visuals::synchronize_quality_tier(
                self.quality_tier,
                select_pressed && !self.select_held,
                core_override,
            );
            self.select_held = select_pressed;
            self.visuals.set_quality_tier(self.quality_tier);
        }

        fn persist_record(&mut self) {
            let state = self.gameplay.state();
            let next = PersistentRecord {
                best_score: self.record.best_score.max(state.run.best_score),
                furthest_stage: self.record.furthest_stage.max(state.run.furthest_stage),
            };
            if next != self.record {
                ferripak::save::write(&save::encode_record(next));
                self.record = next;
            }
        }
    }

    ferripak::game!(GlimmerCircuit);
}
