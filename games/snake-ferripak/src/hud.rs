//! The header and footer text of the Chromium variants, in a 3 x 5 pixel font. Each lit pixel is
//! a small square, rebuilt only when the score line changes.

use ferripak::gpu::{self, Buffer, Program, Uniform};
use ferripak::math::Mat4;
use snake_ecs::Snake;

const VERTEX: &str = "
attribute vec2 a_position;
uniform mat4 u_projection;
void main() { gl_Position = u_projection * vec4(a_position, 0.0, 1.0); }";

const FRAGMENT: &str = "
precision mediump float;
uniform vec4 u_color;
void main() { gl_FragColor = u_color; }";

const INK: [f32; 4] = [0xf4 as f32 / 255.0, 0xf7 as f32 / 255.0, 0xfb as f32 / 255.0, 1.0];
const SHADOW: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const MARGIN: f32 = 20.0;
const RIGHT: f32 = 640.0 - MARGIN;

pub struct Hud {
    program: Program,
    position: u32,
    projection: Uniform,
    color: Uniform,
    squares: Buffer,
    vertices: usize,
    /// Score, best and whether the snake moves, as last drawn.
    shown: Option<(u32, u32, bool)>,
}

impl Hud {
    pub fn new() -> Hud {
        let program = Program::new(VERTEX, FRAGMENT);
        Hud {
            position: program.attribute("a_position"),
            projection: program.uniform("u_projection"),
            color: program.uniform("u_color"),
            program,
            squares: Buffer::vertices(&[]),
            vertices: 0,
            shown: None,
        }
    }

    pub fn draw(&mut self, snake: &Snake) {
        let state = (snake.score, snake.best, snake.moving);
        if self.shown != Some(state) {
            self.shown = Some(state);
            let status = match snake.moving {
                true => format!("SCORE {:02}  BEST {:02}", snake.score, snake.best),
                false => "PRESS D-PAD".to_string(),
            };
            let mut squares = Vec::new();
            text(&mut squares, "SNAKE 3D", MARGIN, 14.0, 3.0);
            text(&mut squares, "FERRIPAK", RIGHT - width("FERRIPAK", 2.0), 19.0, 2.0);
            text(&mut squares, "D-PAD: STEER  A: RESTART", MARGIN, 338.0, 2.0);
            text(&mut squares, &status, RIGHT - width(&status, 2.0), 338.0, 2.0);
            self.squares.update(&squares);
            self.vertices = squares.len() / 2;
        }

        gpu::disable(gpu::DEPTH_TEST);
        gpu::disable(gpu::CULL_FACE);
        self.program.bind();
        gpu::attribute(self.position, &self.squares, 2, 2, 0);
        // Pixel coordinates, y down. The shadow sits one pixel down and right.
        let pixels = Mat4::orthographic(0.0, 640.0, 360.0, 0.0, -1.0, 1.0);
        for (projection, color) in [(pixels * Mat4::translation(1.0, 1.0, 0.0), SHADOW), (pixels, INK)] {
            self.projection.set_mat4(&projection);
            self.color.set_vec4(color);
            gpu::draw_vertices(self.vertices);
        }
    }
}

/// Each character takes 3 pixels and a 1-pixel gap, all `scale` screen pixels wide.
fn width(line: &str, scale: f32) -> f32 {
    (line.len() * 4) as f32 * scale - scale
}

/// Adds two triangles per lit pixel of `line`, with its top-left corner at `x`, `y`.
fn text(squares: &mut Vec<f32>, line: &str, x: f32, y: f32, scale: f32) {
    for (i, character) in line.chars().enumerate() {
        for (row, bits) in glyph(character).into_iter().enumerate() {
            for column in 0..3 {
                if bits & (0b100 >> column) == 0 {
                    continue;
                }
                let left = x + (i * 4 + column) as f32 * scale;
                let top = y + row as f32 * scale;
                let (right, bottom) = (left + scale, top + scale);
                squares.extend([left, top, right, top, right, bottom, left, top, right, bottom, left, bottom]);
            }
        }
    }
}

/// Five rows of three pixels, top first; 0b100 is the left column.
fn glyph(character: char) -> [u8; 5] {
    match character {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        _ => [0; 5],
    }
}
