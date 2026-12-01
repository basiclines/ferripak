use raylib::*;
use ferripak::button;

struct Probe {
    camera: Camera3D,
    frame: u32,
}

impl ferripak::Game for Probe {
    fn start() -> Self {
        InitWindow();
        let camera = Camera3D { position: vec3(4.0, 3.0, 4.0), target: vec3(0.0, 0.0, 0.0), up: vec3(0.0, 1.0, 0.0), fovy: 45.0, projection: CAMERA_PERSPECTIVE };
        Probe { camera, frame: 0 }
    }

    fn update(&mut self) {
        self.frame += 1;
        let pressed = ferripak::buttons(0) & button::A != 0;
        let cube = if pressed { Color::hex(0xff5a36) } else { Color::hex(0x36c2ff) };
        BeginDrawing();
        ClearBackground(Color::hex(0x101820));
        BeginMode3D(self.camera);
        rlPushMatrix();
        rlRotatef(self.frame as f32, 0.0, 1.0, 0.0);
        DrawCube(vec3(0.0, 0.0, 0.0), 1.5, 1.5, 1.5, cube);
        rlPopMatrix();
        EndMode3D();
        DrawText(c"RAYLIB ON FERRIPAK", 20, 20, 20, Color::WHITE);
        DrawText(c"HOLD A", 20, 320, 20, Color::WHITE);
        EndDrawing();
    }
}

ferripak::game!(Probe);
