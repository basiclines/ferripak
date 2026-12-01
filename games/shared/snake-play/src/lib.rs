//! Plays the shared Snake rules (snake-ecs) on Ferripak: RetroPad D-pad and analog stick go in,
//! and sounds, haptic rumble, save-state snapshots and the best score come out.

use bevy_ecs::message::Messages;
use bevy_ecs::prelude::*;
use ferripak::audio::{self, Wave};
use ferripak::button::*;
use ferripak::sys;
use snake_ecs::{Delta, Press, Segment, Snake, Sound, advance, load_world, reset_world, save_world, spawn_snake, steer};

/// The Web Audio blips of the Chromium variants: a rising chirp and a falling thud.
const EAT: audio::Sound = audio::Sound { wave: Wave::Sine, from_hz: 660.0, to_hz: 990.0, seconds: 0.12, volume: 0.25 };
const CRASH: audio::Sound = audio::Sound { wave: Wave::Sine, from_hz: 180.0, to_hz: 90.0, seconds: 0.3, volume: 0.25 };
const PRESSES: [(u16, Press); 5] =
    [(UP, Press::Up), (DOWN, Press::Down), (LEFT, Press::Left), (RIGHT, Press::Right), (A, Press::Restart)];

pub struct Play {
    world: World,
    schedule: Schedule,
    segments: QueryState<&'static Segment>,
    held: u16,
    /// The best score in the save RAM, as a little-endian u32 in its first 4 bytes.
    saved_best: u32,
    rumble_frames: u8,
    rumble_strong: f32,
    rumble_weak: f32,
}

/// The board after one frame of play.
pub struct Frame<'a> {
    pub snake: &'a Snake,
    /// The body cubes, head first.
    pub segments: Vec<Segment>,
    /// What the snake did this frame, already played.
    pub sound: Option<Sound>,
}

impl Play {
    pub const STATE_CAPACITY: usize = 3072;

    pub fn new() -> Play {
        register_input_labels();
        let mut world = World::new();
        world.init_resource::<Snake>();
        world.insert_resource(Delta(1.0 / 60.0));
        world.init_resource::<Messages<Press>>();
        world.init_resource::<Messages<Sound>>();
        let mut startup = Schedule::default();
        startup.add_systems(spawn_snake);
        startup.run(&mut world);
        let mut schedule = Schedule::default();
        schedule.add_systems((steer, advance).chain());

        let mut best = [0; 4];
        ferripak::save::read(&mut best);
        let saved_best = u32::from_le_bytes(best);
        world.resource_mut::<Snake>().best = saved_best;
        Play {
            segments: world.query(),
            world,
            schedule,
            held: 0,
            saved_best,
            rumble_frames: 0,
            rumble_strong: 0.0,
            rumble_weak: 0.0,
        }
    }

    pub fn reset(&mut self) {
        reset_world(&mut self.world);
        self.held = 0;
        self.rumble_frames = 0;
        ferripak::rumble(0, 0.0, 0.0);
    }

    pub fn save_state(&self) -> Vec<u8> {
        save_world(&self.world)
    }

    pub fn load_state(&mut self, data: &[u8]) -> bool {
        if !load_world(&mut self.world, data) {
            return false;
        }
        self.rumble_frames = 0;
        ferripak::rumble(0, 0.0, 0.0);
        true
    }

    /// Reads the RetroPad (D-pad + left analog stick) and runs one 1/60 s step of the rules.
    pub fn update(&mut self) -> Frame<'_> {
        let mut held = ferripak::buttons(0);
        let (sx, sy) = ferripak::stick_left(0);
        if sx < -0.45 {
            held |= LEFT;
        } else if sx > 0.45 {
            held |= RIGHT;
        }
        if sy < -0.45 {
            held |= UP;
        } else if sy > 0.45 {
            held |= DOWN;
        }

        let pressed = held & !self.held;
        self.held = held;
        for (button, press) in PRESSES {
            if pressed & button != 0 {
                self.world.write_message(press);
            }
        }
        self.schedule.run(&mut self.world);
        self.world.resource_mut::<Messages<Press>>().update();
        let sound = self.world.resource_mut::<Messages<Sound>>().drain().last();
        match sound {
            Some(Sound::Eat) => {
                audio::play(EAT);
                self.rumble_frames = 6;
                self.rumble_strong = 0.0;
                self.rumble_weak = 0.38;
            }
            Some(Sound::Crash) => {
                audio::play(CRASH);
                self.rumble_frames = 14;
                self.rumble_strong = 0.80;
                self.rumble_weak = 0.45;
            }
            None => {}
        }

        if self.rumble_frames > 0 {
            ferripak::rumble(0, self.rumble_strong, self.rumble_weak);
            self.rumble_frames -= 1;
        } else {
            ferripak::rumble(0, 0.0, 0.0);
        }

        let snake = self.world.resource::<Snake>();
        if snake.best != self.saved_best {
            self.saved_best = snake.best;
            ferripak::save::write(&snake.best.to_le_bytes());
        }
        let mut segments: Vec<Segment> = self.segments.iter(&self.world).copied().collect();
        segments.sort_by_key(|segment| segment.index);
        Frame { snake, segments, sound }
    }
}

fn register_input_labels() {
    ferripak::set_button_label(0, UP, "Steer Up");
    ferripak::set_button_label(0, DOWN, "Steer Down");
    ferripak::set_button_label(0, LEFT, "Steer Left");
    ferripak::set_button_label(0, RIGHT, "Steer Right");
    ferripak::set_button_label(0, A, "Restart");
    ferripak::set_analog_label(0, sys::ANALOG_LEFT, sys::ANALOG_X, "Analog Steer X");
    ferripak::set_analog_label(0, sys::ANALOG_LEFT, sys::ANALOG_Y, "Analog Steer Y");
}
