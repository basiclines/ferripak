//! Snake 3D for Ferripak Core: shared Bevy ECS rules from `games/shared/snake-ecs`, drawn on the GPU
//! like the Three.js variant. The D-pad steers, A restarts, and the best score survives restarts.

mod hud;
mod scene;

use snake_play::Play;

struct Game {
    play: Play,
    scene: scene::Scene,
    hud: hud::Hud,
}

impl ferripak::Game for Game {
    const STATE_CAPACITY: usize = Play::STATE_CAPACITY;

    fn start() -> Game {
        Game { play: Play::new(), scene: scene::Scene::new(), hud: hud::Hud::new() }
    }

    fn update(&mut self) {
        let frame = self.play.update();
        self.scene.draw(frame.snake, &frame.segments);
        self.hud.draw(frame.snake);
    }

    fn reset(&mut self) -> bool {
        self.play.reset();
        true
    }

    fn save_state(&self) -> Option<Vec<u8>> {
        Some(self.play.save_state())
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        self.play.load_state(data)
    }
}

ferripak::game!(Game);
