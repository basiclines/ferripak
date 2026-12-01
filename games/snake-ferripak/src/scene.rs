//! The board, snake and pill, lit like the Three.js variant: MeshStandardMaterial under a
//! hemisphere light and a sun, without its shiny highlights. Lighting runs per vertex, which is
//! exact for the flat cube faces.

use ferripak::gpu::{self, Buffer, Program, Uniform};
use ferripak::math::Mat4;
use snake_ecs::{GRID, PALETTES, Segment, Snake};

/// Three.js's light math in linear color: a sky-to-ground hemisphere light (white over 0x445566,
/// intensity 1.6) plus a sun from (-4, 10, 6) at 2.4, both through a Lambert BRDF (color / pi),
/// then the glow, then gamma 2.2 back to screen color.
const VERTEX: &str = "
attribute vec3 a_position;
attribute vec3 a_normal;
uniform mat4 u_view_projection;
uniform mat4 u_model;
uniform vec3 u_color;
uniform vec3 u_emissive;
varying vec3 v_color;
void main() {
    vec3 n = normalize((u_model * vec4(a_normal, 0.0)).xyz);
    vec3 hemisphere = mix(vec3(0.0546, 0.0892, 0.1332), vec3(1.0), 0.5 * n.y + 0.5) * 1.6;
    float sun = max(dot(n, normalize(vec3(-4.0, 10.0, 6.0))), 0.0) * 2.4;
    vec3 linear = u_color * (hemisphere + sun) / 3.14159 + u_emissive;
    v_color = pow(linear, vec3(1.0 / 2.2));
    gl_Position = u_view_projection * u_model * vec4(a_position, 1.0);
}";

const FRAGMENT: &str = "
precision mediump float;
varying vec3 v_color;
void main() { gl_FragColor = vec4(v_color, 1.0); }";

/// The floor is a 12 x 0.3 x 12 box whose top sits at y = 0.
const FLOOR: Mat4 = Mat4([
    GRID as f32, 0., 0., 0.,
    0., 0.3, 0., 0.,
    0., 0., GRID as f32, 0.,
    0., -0.15, 0., 1.,
]);
/// The pill is a sphere 0.3 in radius; the mesh is 1 across.
const PILL_SIZE: f32 = 0.6;
/// How much the pill glows in its own color.
const GLOW: f32 = 0.35;

struct Mesh {
    vertices: Buffer,
    indices: Buffer,
}

pub struct Scene {
    program: Program,
    model: Uniform,
    color: Uniform,
    emissive: Uniform,
    attributes: [u32; 2],
    cube: Mesh,
    sphere: Mesh,
}

impl Scene {
    pub fn new() -> Scene {
        let program = Program::new(VERTEX, FRAGMENT);
        program.bind();
        // Three.js's PerspectiveCamera(42, 640 / 360, 0.1, 100) at (0, 13, 9) looking at (0, 0, 0.8).
        let lens = Mat4::perspective(42f32.to_radians(), 640.0 / 360.0, 0.1, 100.0);
        let camera = Mat4::look_at([0.0, 13.0, 9.0], [0.0, 0.0, 0.8], [0.0, 1.0, 0.0]);
        program.uniform("u_view_projection").set_mat4(&(lens * camera));
        let mesh = |(vertices, indices): (Vec<f32>, Vec<u16>)| Mesh {
            vertices: Buffer::vertices(&vertices),
            indices: Buffer::indices(&indices),
        };
        Scene {
            model: program.uniform("u_model"),
            color: program.uniform("u_color"),
            emissive: program.uniform("u_emissive"),
            attributes: ["a_position", "a_normal"].map(|name| program.attribute(name)),
            program,
            cube: mesh(ferripak::mesh::cube()),
            sphere: mesh(ferripak::mesh::sphere(16, 12)),
        }
    }

    pub fn draw(&self, snake: &Snake, segments: &[Segment]) {
        let colors = &PALETTES[snake.palette];
        let [red, green, blue] = screen(colors.sky);
        gpu::clear([red, green, blue, 1.0]);
        gpu::enable(gpu::DEPTH_TEST);
        gpu::enable(gpu::CULL_FACE);
        self.program.bind();

        self.emissive.set_vec3([0.0; 3]);
        self.use_mesh(&self.cube);
        self.draw_mesh(&self.cube, &FLOOR, colors.floor);
        for segment in segments {
            let [x, y, z, tilt, turn, size] = snake.pose(segment);
            // Three.js turns x, then y, in that order of matrices (Euler order XYZ).
            let model =
                Mat4::translation(x, y, z) * Mat4::rotation_x(tilt) * Mat4::rotation_y(turn) * Mat4::scale(size);
            let color = if segment.index == 0 { colors.head } else { colors.snake };
            self.draw_mesh(&self.cube, &model, color);
        }

        let [_, _, _, _, x, y, z, spin, _] = snake.header(segments.len());
        self.emissive.set_vec3(linear(colors.pill).map(|c| c * GLOW));
        self.use_mesh(&self.sphere);
        let model = Mat4::translation(x, y, z) * Mat4::rotation_y(spin) * Mat4::scale(PILL_SIZE);
        self.draw_mesh(&self.sphere, &model, colors.pill);

        for index in self.attributes {
            gpu::disable_attribute(index);
        }
    }

    fn use_mesh(&self, mesh: &Mesh) {
        let [position, normal] = self.attributes;
        gpu::attribute(position, &mesh.vertices, 3, 6, 0);
        gpu::attribute(normal, &mesh.vertices, 3, 6, 3);
    }

    fn draw_mesh(&self, mesh: &Mesh, model: &Mat4, color: u32) {
        self.model.set_mat4(model);
        self.color.set_vec3(linear(color));
        gpu::draw(&mesh.indices);
    }
}

/// A 0xRRGGBB color as the 0 to 1 values the screen shows.
pub fn screen(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32 / 255.0)
}

/// A 0xRRGGBB color in linear light, where lighting adds up.
fn linear(rgb: u32) -> [f32; 3] {
    screen(rgb).map(|c| c.powf(2.2))
}
