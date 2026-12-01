//! Snake 3D drawn with raylib: the rules, board, cubes, pill, camera and light of snake-ferripak, with
//! raylib's models, camera and text in place of its hand-written renderer.

use std::ffi::{CStr, CString};

use raylib::*;
use snake_ecs::{GRID, PALETTES, Snake};
use snake_play::{Frame, Play};

/// snake-ferripak's light in raylib's names: Three.js's hemisphere light and sun through a Lambert
/// BRDF in linear color, then gamma 2.2 back to the screen. raylib passes the tint as colDiffuse.
const VERTEX: &CStr = c"
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matNormal;
uniform vec4 colDiffuse;
uniform vec3 emissive;
varying vec3 color;
void main() {
    vec3 n = normalize((matNormal * vec4(vertexNormal, 0.0)).xyz);
    vec3 hemisphere = mix(vec3(0.0546, 0.0892, 0.1332), vec3(1.0), 0.5 * n.y + 0.5) * 1.6;
    float sun = max(dot(n, normalize(vec3(-4.0, 10.0, 6.0))), 0.0) * 2.4;
    vec3 linear = pow(colDiffuse.rgb, vec3(2.2)) * (hemisphere + sun) / 3.14159 + emissive;
    color = pow(linear, vec3(1.0 / 2.2));
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

const FRAGMENT: &CStr = c"
precision mediump float;
varying vec3 color;
void main() { gl_FragColor = vec4(color, 1.0); }";

/// Three.js's PerspectiveCamera(42) at (0, 13, 9) looking at (0, 0, 0.8).
const CAMERA: Camera3D = Camera3D {
    position: vec3(0.0, 13.0, 9.0),
    target: vec3(0.0, 0.0, 0.8),
    up: vec3(0.0, 1.0, 0.0),
    fovy: 42.0,
    projection: CAMERA_PERSPECTIVE,
};
const UP: Vector3 = vec3(0.0, 1.0, 0.0);
/// The pill is a sphere 0.3 in radius; the mesh is 1 across.
const PILL_SIZE: f32 = 0.6;
/// How much the pill glows in its own color.
const GLOW: f32 = 0.35;
const INK: Color = Color::hex(0xf4f7fb);
const MARGIN: i32 = 20;

struct Game {
    play: Play,
    shader: Shader,
    emissive: i32,
    cube: Model,
    sphere: Model,
}

impl ferripak::Game for Game {
    const STATE_CAPACITY: usize = Play::STATE_CAPACITY;

    fn start() -> Game {
        InitWindow();
        let shader = LoadShaderFromMemory(Some(VERTEX), FRAGMENT);
        let model = |mesh| {
            let mut model = LoadModelFromMesh(mesh);
            model.set_shader(shader);
            model
        };
        Game {
            play: Play::new(),
            emissive: GetShaderLocation(shader, c"emissive"),
            cube: model(GenMeshCube(1.0, 1.0, 1.0)),
            sphere: model(GenMeshSphere(0.5, 12, 16)),
            shader,
        }
    }

    fn update(&mut self) {
        let Frame { snake, segments, .. } = self.play.update();
        let colors = &PALETTES[snake.palette];
        BeginDrawing();
        ClearBackground(Color::hex(colors.sky));
        BeginMode3D(CAMERA);

        SetShaderValue(self.shader, self.emissive, &[0.0f32; 3]);
        // The floor is a 12 x 0.3 x 12 box whose top sits at y = 0.
        let floor = vec3(GRID as f32, 0.3, GRID as f32);
        DrawModelEx(self.cube, vec3(0.0, -0.15, 0.0), UP, 0.0, floor, Color::hex(colors.floor));
        for segment in &segments {
            let [x, y, z, tilt, turn, size] = snake.pose(segment);
            let color = if segment.index == 0 { colors.head } else { colors.snake };
            // Three.js turns x, then y (Euler order XYZ); the matrix stack applies its last call first.
            rlPushMatrix();
            rlTranslatef(x, y, z);
            rlRotatef(tilt.to_degrees(), 1.0, 0.0, 0.0);
            rlRotatef(turn.to_degrees(), 0.0, 1.0, 0.0);
            DrawModel(self.cube, Vector3::default(), size, Color::hex(color));
            rlPopMatrix();
        }

        let [_, _, _, _, x, y, z, spin, _] = snake.header(segments.len());
        SetShaderValue(self.shader, self.emissive, &linear(colors.pill).map(|c| c * GLOW));
        let size = vec3(PILL_SIZE, PILL_SIZE, PILL_SIZE);
        DrawModelEx(self.sphere, vec3(x, y, z), UP, spin.to_degrees(), size, Color::hex(colors.pill));
        EndMode3D();

        begin_virtual_2d();
        hud(snake);
        end_virtual_2d();
        EndDrawing();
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

/// The header and footer of the other variants, in raylib's built-in font at whole multiples of
/// its 10-pixel size, so every glyph pixel stays square.
fn hud(snake: &Snake) {
    let status = match snake.moving {
        true => format!("SCORE {:02}  BEST {:02}", snake.score, snake.best),
        false => "PRESS D-PAD".to_string(),
    };
    text("SNAKE 3D", MARGIN, 14, 20);
    text_right("RAYLIB", 19, 10);
    text("D-PAD: STEER  A: RESTART", MARGIN, 338, 10);
    text_right(&status, 338, 10);
}

/// Draws `line` from its top-left corner, over a shadow one pixel down and right.
fn text(line: &str, x: i32, y: i32, size: i32) {
    let line = CString::new(line).unwrap();
    DrawText(&line, x + 1, y + 1, size, Color::BLACK);
    DrawText(&line, x, y, size, INK);
}

fn text_right(line: &str, y: i32, size: i32) {
    let width = MeasureText(&CString::new(line).unwrap(), size);
    text(line, SCREEN_WIDTH - MARGIN - width, y, size);
}

/// A 0xRRGGBB color in linear light, where lighting adds up.
fn linear(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((rgb >> shift) & 255) as f32 / 255.0).powf(2.2))
}

ferripak::game!(Game);
