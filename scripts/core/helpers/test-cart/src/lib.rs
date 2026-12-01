//! A tiny Ferripak game for scripts/core/check.sh. The D-pad picks the clear colour, B draws a
//! magenta square, L2 draws a cyan texture it rendered off screen, A plays a tone, and each frame
//! draws a small Mandelbrot set nobody sees so the interpreter and native code can be timed. Each
//! start counts itself in the save RAM. The other buttons each break a rule to prove the core
//! stops the game instead of crashing: Select reads outside memory, Start, L, R, R2, L3 and X
//! misuse the GPU API, and Y sends half an audio frame.

use ferripak::audio::{self, Sound, Wave};
use ferripak::button::*;
use ferripak::gpu::{self, Buffer, Program, Uniform};
use ferripak::sys;
use std::hint::black_box;

struct Cart {
    frame: u32,
    square: Program,
    corners: Buffer,
    triangles: Buffer,
    position: u32,
    color: Uniform,
    copy: Program,
    copy_position: u32,
    copy_unit: Uniform,
    target: u32,
    target_texture: u32,
}

impl ferripak::Game for Cart {
    fn start() -> Cart {
        ferripak::trace("hello from the test cart");
        let mut saved = [0; 4];
        ferripak::save::read(&mut saved);
        let loads = u32::from_le_bytes(saved) + 1;
        ferripak::save::write(&loads.to_le_bytes());
        ferripak::trace(&format!("loads {loads}"));
        let square = Program::new(
            "attribute vec2 a_position; void main() { gl_Position = vec4(a_position, 0.0, 1.0); }",
            "precision mediump float; uniform vec4 u_color; void main() { gl_FragColor = u_color; }",
        );
        let copy = Program::new(
            "attribute vec2 a_position; varying vec2 v_unused; varying vec2 v_uv; void main() { v_unused = a_position; v_uv = a_position * 0.5 + 0.5; gl_Position = vec4(a_position, 0.0, 1.0); }",
            "precision mediump float; uniform sampler2D u_unit; varying vec2 v_uv; void main() { gl_FragColor = texture2D(u_unit, v_uv); }",
        );
        let (target, target_texture) = unsafe { render_target() };
        Cart {
            copy_position: copy.attribute("a_position"),
            copy_unit: copy.uniform("u_unit"),
            copy,
            target,
            target_texture,
            frame: 0,
            position: square.attribute("a_position"),
            color: square.uniform("u_color"),
            square,
            corners: Buffer::vertices(&[-0.5, -0.5, 0.5, -0.5, 0.5, 0.5, -0.5, 0.5]),
            triangles: Buffer::indices(&[0, 1, 2, 0, 2, 3]),
        }
    }

    fn update(&mut self) {
        self.frame += 1;
        black_box(mandelbrot(black_box(self.frame)));

        let held = ferripak::buttons(0);
        let [red, green, blue] = if held & UP != 0 {
            [0.9, 0.1, 0.1]
        } else if held & DOWN != 0 {
            [0.1, 0.8, 0.2]
        } else if held & LEFT != 0 {
            [0.1, 0.3, 0.9]
        } else if held & RIGHT != 0 {
            [0.9, 0.8, 0.1]
        } else {
            [0.15, 0.15, 0.17]
        };
        gpu::clear([red, green, blue, 1.0]);

        if held & B != 0 {
            self.square.bind();
            self.color.set_vec4([1.0, 0.0, 1.0, 1.0]);
            gpu::attribute(self.position, &self.corners, 2, 2, 0);
            gpu::draw(&self.triangles);
        }
        if held & L2 != 0 {
            unsafe {
                sys::bind_framebuffer(sys::FRAMEBUFFER, self.target);
                sys::viewport(0, 0, 16, 16);
                gpu::clear([0.0, 1.0, 1.0, 1.0]);
                sys::bind_framebuffer(sys::FRAMEBUFFER, 0);
                sys::viewport(0, 0, 640, 360);
                self.copy.bind();
                sys::active_texture(sys::TEXTURE0 + 1);
                sys::bind_texture(sys::TEXTURE_2D, self.target_texture);
            }
            self.copy_unit.set_i32(1);
            gpu::attribute(self.copy_position, &self.corners, 2, 2, 0);
            gpu::draw(&self.triangles);
        }
        if held & A != 0 {
            audio::play(Sound { wave: Wave::Sine, from_hz: 440.0, to_hz: 440.0, seconds: 0.1, volume: 0.25 });
        }
        unsafe {
            if held & Y != 0 {
                sys::audio([0; 3].as_ptr(), 3);
            }
            if held & SELECT != 0 {
                // Hand what it reads to the host: native code skips loads whose value nobody uses.
                sys::clear(std::ptr::read_volatile(0xFFFF_FFF0 as *const u32));
            }
            if held & START != 0 {
                sys::use_program(sys::create_buffer());
            }
            if held & L != 0 {
                sys::bind_buffer(sys::ARRAY_BUFFER, 0);
                sys::vertex_attrib_pointer(self.position, 2, sys::FLOAT, 0, 0, 0);
            }
            if held & R != 0 {
                sys::bind_buffer(sys::ELEMENT_ARRAY_BUFFER, 0);
                sys::draw_elements(sys::TRIANGLES, 6, sys::UNSIGNED_SHORT, 0);
            }
            if held & R2 != 0 {
                sys::bind_texture(sys::TEXTURE_2D, self.target_texture);
                sys::tex_image_2d(sys::TEXTURE_2D, 0, sys::RGBA, 2, 2, sys::UNSIGNED_BYTE, [0u8; 15].as_ptr(), 15);
            }
            if held & L3 != 0 {
                let texture = sys::create_texture();
                sys::framebuffer_texture_2d(sys::FRAMEBUFFER, sys::COLOR_ATTACHMENT0, sys::TEXTURE_2D, texture, 0);
            }
        }
        if held & X != 0 {
            Program::new("this isn't GLSL", "void main() {}");
        }
    }
}

ferripak::game!(Cart);

/// A 16 x 16 texture with a framebuffer that draws into it.
unsafe fn render_target() -> (u32, u32) {
    unsafe {
        let texture = sys::create_texture();
        sys::bind_texture(sys::TEXTURE_2D, texture);
        sys::tex_image_2d(sys::TEXTURE_2D, 0, sys::RGBA, 16, 16, sys::UNSIGNED_BYTE, std::ptr::null(), 0);
        sys::tex_parameteri(sys::TEXTURE_2D, sys::TEXTURE_MIN_FILTER, sys::NEAREST);
        sys::tex_parameteri(sys::TEXTURE_2D, sys::TEXTURE_MAG_FILTER, sys::NEAREST);
        let framebuffer = sys::create_framebuffer();
        sys::bind_framebuffer(sys::FRAMEBUFFER, framebuffer);
        sys::framebuffer_texture_2d(sys::FRAMEBUFFER, sys::COLOR_ATTACHMENT0, sys::TEXTURE_2D, texture, 0);
        sys::bind_framebuffer(sys::FRAMEBUFFER, 0);
        (framebuffer, texture)
    }
}

/// Counts escape iterations over a 64 x 36 grid, at most 64 each, nudged along by the frame.
fn mandelbrot(frame: u32) -> u32 {
    let shift = (frame % 64) as f32 / 256.0;
    let mut total = 0;
    for y in 0..36 {
        for x in 0..64 {
            let (cx, cy) = (x as f32 / 24.0 - 2.0 + shift, y as f32 / 18.0 - 1.0);
            let (mut zx, mut zy, mut steps) = (0.0f32, 0.0f32, 0);
            while steps < 64 && zx * zx + zy * zy < 4.0 {
                (zx, zy) = (zx * zx - zy * zy + cx, 2.0 * zx * zy + cy);
                steps += 1;
            }
            total += steps;
        }
    }
    total
}
