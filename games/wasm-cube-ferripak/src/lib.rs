//! WASM Cube for Ferripak Core. The D-pad moves a spinning cube and A makes it pulse. It matches
//! wasm-cube's software renderer, but the GPU draws it.

use ferripak::button::*;
use ferripak::gpu::{self, Buffer, Program, Uniform};
use ferripak::math::Mat4;

const DT: f32 = 1.0 / 60.0;
const SPEED: f32 = 3.3;
/// Pixels per world unit, like the Three.js game, so the 640 x 360 screen is 10.7 x 6 units.
const SCALE: f32 = 60.0;
const TILT: f32 = 0.42;
const BACKGROUND: [f32; 4] = [15.0 / 255.0, 23.0 / 255.0, 36.0 / 255.0, 1.0];
/// One color per face, in the mesh's order: +x, -x, +y, -y, +z, -z.
const FACE_COLORS: [u32; 6] = [0xff7a1a, 0xffb02e, 0xffd166, 0xe8590c, 0xff5436, 0xf59f00];
/// How long A makes the cube pulse: 220 ms, like the original.
const PULSE_FRAMES: u32 = 13;

const VERTEX: &str = "
attribute vec3 a_position;
attribute vec3 a_normal;
attribute vec3 a_color;
uniform mat4 u_projection;
uniform mat4 u_model;
varying vec3 v_color;
void main() {
    vec3 normal = normalize((u_model * vec4(a_normal, 0.0)).xyz);
    float light = max(dot(normal, vec3(-0.4, 0.6, 0.7)), 0.0);
    v_color = a_color * (0.55 + 0.45 * light);
    gl_Position = u_projection * u_model * vec4(a_position, 1.0);
}";

const FRAGMENT: &str = "
precision mediump float;
varying vec3 v_color;
void main() { gl_FragColor = vec4(v_color, 1.0); }";

struct Cube {
    x: f32,
    y: f32,
    spin: f32,
    pulse: u32,
    held: u16,
    program: Program,
    model: Uniform,
    vertices: Buffer,
    colors: Buffer,
    indices: Buffer,
    attributes: [u32; 3],
}

impl ferripak::Game for Cube {
    fn start() -> Cube {
        let (vertices, indices) = ferripak::mesh::cube();
        let colors: Vec<f32> = FACE_COLORS
            .iter()
            .flat_map(|&rgb| [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32 / 255.0).repeat(4))
            .collect();
        let program = Program::new(VERTEX, FRAGMENT);
        program.bind();
        let (w, h) = (320.0 / SCALE, 180.0 / SCALE);
        program.uniform("u_projection").set_mat4(&Mat4::orthographic(-w, w, -h, h, -10.0, 10.0));
        Cube {
            x: 0.0,
            y: 0.0,
            spin: 0.5,
            pulse: 0,
            held: 0,
            model: program.uniform("u_model"),
            attributes: ["a_position", "a_normal", "a_color"].map(|name| program.attribute(name)),
            program,
            vertices: Buffer::vertices(&vertices),
            colors: Buffer::vertices(&colors),
            indices: Buffer::indices(&indices),
        }
    }

    fn update(&mut self) {
        let held = ferripak::buttons(0);
        let axis = |plus, minus| (held & plus != 0) as i32 as f32 - (held & minus != 0) as i32 as f32;
        self.x = (self.x + DT * SPEED * axis(RIGHT, LEFT)).clamp(-4.5, 4.5);
        self.y = (self.y + DT * SPEED * axis(UP, DOWN)).clamp(-1.9, 1.9);
        self.spin += DT * 0.6;
        if held & !self.held & A != 0 {
            self.pulse = PULSE_FRAMES;
        }
        self.held = held;
        self.pulse = self.pulse.saturating_sub(1);
        let size = if self.pulse > 0 { 1.16 } else { 1.0 };

        gpu::clear(BACKGROUND);
        gpu::enable(gpu::CULL_FACE);
        self.program.bind();
        self.model.set_mat4(
            &(Mat4::translation(self.x, self.y, 0.0)
                * Mat4::rotation_x(TILT)
                * Mat4::rotation_y(self.spin)
                * Mat4::scale(size)),
        );
        let [position, normal, color] = self.attributes;
        gpu::attribute(position, &self.vertices, 3, 6, 0);
        gpu::attribute(normal, &self.vertices, 3, 6, 3);
        gpu::attribute(color, &self.colors, 3, 3, 0);
        gpu::draw(&self.indices);
    }
}

ferripak::game!(Cube);
