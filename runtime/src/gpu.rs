//! The GL objects a game owns. Games name them with small handles (1, 2, 3...) instead of raw GL
//! names, so they can't touch RetroArch's own objects or pass a buffer where a program belongs.

use std::ffi::{CString, c_char, c_void};

use crate::gl::{self, Gl};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Buffer,
    Shader,
    Program,
    Texture,
    Framebuffer,
    Renderbuffer,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Buffer => "a buffer",
            Kind::Shader => "a shader",
            Kind::Program => "a program",
            Kind::Texture => "a texture",
            Kind::Framebuffer => "a framebuffer",
            Kind::Renderbuffer => "a renderbuffer",
        }
    }
}

/// Capabilities RetroArch or a game may leave on. Each frame starts and ends with them off.
const CAPABILITIES: [u32; 5] = [gl::BLEND, gl::CULL_FACE, gl::DEPTH_TEST, gl::SCISSOR_TEST, gl::STENCIL_TEST];
/// The ones games may turn on.
const GAME_CAPABILITIES: [u32; 3] = [gl::BLEND, gl::CULL_FACE, gl::DEPTH_TEST];

pub struct Gpu {
    pub gl: Gl,
    /// Handle `n` is `objects[n - 1]`. Handle 0 means none.
    objects: Vec<(Kind, u32)>,
    /// The GL buffers bound now, or 0. Attributes and indices must come from a game's buffer,
    /// never from a host pointer.
    array_buffer: u32,
    element_buffer: u32,
    /// RetroArch's framebuffer for this frame, which games bind as framebuffer 0.
    screen: u32,
    /// The game's framebuffer and renderbuffer bound now, or 0. Games can only change their own.
    framebuffer: u32,
    renderbuffer: u32,
    /// The texture bound to each unit, or 0, and the active unit.
    textures: Vec<u32>,
    unit: usize,
    max_attributes: u32,
    /// The core's own program for `release_texture`, or 0 if it didn't build.
    sampling_program: u32,
}

impl Gpu {
    pub fn new(gl: Gl) -> Gpu {
        let (mut max_attributes, mut units) = (0, 0);
        unsafe {
            (gl.get_integerv)(gl::MAX_VERTEX_ATTRIBS, &mut max_attributes);
            (gl.get_integerv)(gl::MAX_COMBINED_TEXTURE_IMAGE_UNITS, &mut units);
        }
        let mut gpu = Gpu {
            gl,
            objects: Vec::new(),
            array_buffer: 0,
            element_buffer: 0,
            screen: 0,
            framebuffer: 0,
            renderbuffer: 0,
            textures: vec![0; units.max(1) as usize],
            unit: 0,
            max_attributes: max_attributes as u32,
            sampling_program: 0,
        };
        gpu.sampling_program = gpu.build_sampling_program().unwrap_or(0);
        gpu
    }

    /// A program that samples texture unit 0, built before the game makes any objects and then
    /// taken out of the game's handles.
    fn build_sampling_program(&mut self) -> Result<u32, String> {
        let program = (|| {
            let vertex = self.create_shader(gl::VERTEX_SHADER, b"void main() { gl_Position = vec4(0.0); }")?;
            let fragment = self.create_shader(
                gl::FRAGMENT_SHADER,
                b"precision mediump float; uniform sampler2D unit; void main() { gl_FragColor = texture2D(unit, vec2(0.0)); }",
            )?;
            let handle = self.create_program(vertex, fragment)?;
            self.object(handle, Kind::Program)
        })();
        for (kind, name) in self.objects.drain(..) {
            if kind == Kind::Shader {
                unsafe { (self.gl.delete_shader)(name) };
            }
        }
        program
    }

    /// Points GL at this frame's framebuffer and resets the state games may change.
    pub fn begin_frame(&mut self, framebuffer: u32, width: i32, height: i32) {
        self.screen = framebuffer;
        unsafe {
            (self.gl.bind_framebuffer)(gl::FRAMEBUFFER, framebuffer);
            (self.gl.viewport)(0, 0, width, height);
        }
        self.release_texture();
        self.reset();
    }

    /// RetroArch draws our last frame to the screen by sampling the framebuffer's texture, and
    /// leaves it bound. Mesa only rebinds textures for programs that sample, and game programs
    /// don't, so the driver would think every game draw reads the framebuffer it writes. On the
    /// Pi's GPU that splits the frame into one job per draw. Unbinding the texture and validating
    /// it with a sampling program fixes that. A one-vertex triangle list draws nothing, so it
    /// costs no GPU work.
    fn release_texture(&self) {
        if self.sampling_program == 0 {
            return;
        }
        let gl = &self.gl;
        unsafe {
            (gl.active_texture)(gl::TEXTURE0);
            (gl.bind_texture)(gl::TEXTURE_2D, 0);
            (gl.use_program)(self.sampling_program);
            (gl.draw_arrays)(gl::TRIANGLES, 0, 1);
        }
    }

    /// Unbinds the game's objects and puts back GL's default state, so neither the next frame
    /// nor RetroArch's own drawing inherits them.
    pub fn reset(&mut self) {
        let gl = &self.gl;
        unsafe {
            (gl.use_program)(0);
            (gl.bind_buffer)(gl::ARRAY_BUFFER, 0);
            (gl.bind_buffer)(gl::ELEMENT_ARRAY_BUFFER, 0);
            (gl.bind_framebuffer)(gl::FRAMEBUFFER, self.screen);
            (gl.bind_renderbuffer)(gl::RENDERBUFFER, 0);
            for (unit, texture) in self.textures.iter_mut().enumerate() {
                if *texture != 0 {
                    (gl.active_texture)(gl::TEXTURE0 + unit as u32);
                    (gl.bind_texture)(gl::TEXTURE_2D, 0);
                    *texture = 0;
                }
            }
            (gl.active_texture)(gl::TEXTURE0);
            for capability in CAPABILITIES {
                (gl.disable)(capability);
            }
            for index in 0..self.max_attributes {
                (gl.disable_vertex_attrib_array)(index);
            }
            (gl.depth_mask)(1);
            (gl.color_mask)(1, 1, 1, 1);
            (gl.depth_func)(gl::LESS);
            (gl.blend_func)(gl::ONE, gl::ZERO);
            (gl.blend_equation)(gl::FUNC_ADD);
        }
        self.array_buffer = 0;
        self.element_buffer = 0;
        self.framebuffer = 0;
        self.renderbuffer = 0;
        self.unit = 0;
    }

    /// Deletes every object the game created while keeping the core's own `sampling_program`.
    /// Used when resetting a game that doesn't handle soft reset itself.
    pub fn delete_game_objects(&mut self) {
        self.reset();
        for (kind, name) in self.objects.drain(..) {
            unsafe {
                match kind {
                    Kind::Buffer => (self.gl.delete_buffers)(1, &name),
                    Kind::Shader => (self.gl.delete_shader)(name),
                    Kind::Program => (self.gl.delete_program)(name),
                    Kind::Texture => (self.gl.delete_textures)(1, &name),
                    Kind::Framebuffer => (self.gl.delete_framebuffers)(1, &name),
                    Kind::Renderbuffer => (self.gl.delete_renderbuffers)(1, &name),
                }
            }
        }
    }

    /// Deletes every object the game and the core created. Needs the context current.
    pub fn delete_all(&mut self) {
        unsafe { (self.gl.delete_program)(self.sampling_program) };
        self.delete_game_objects();
    }

    fn add(&mut self, kind: Kind, name: u32) -> u32 {
        self.objects.push((kind, name));
        self.objects.len() as u32
    }

    /// The GL name behind `handle`, which must be of `kind`. Handle 0 stays 0.
    fn object(&self, handle: u32, kind: Kind) -> Result<u32, String> {
        if handle == 0 {
            return Ok(0);
        }
        match self.objects.get(handle as usize - 1) {
            None => Err(format!("handle {handle} doesn't exist")),
            Some(&(found, name)) if found == kind => Ok(name),
            Some(&(found, _)) => Err(format!("handle {handle} is {}, not {}", found.name(), kind.name())),
        }
    }

    fn binding(&mut self, target: u32) -> Result<&mut u32, String> {
        match target {
            gl::ARRAY_BUFFER => Ok(&mut self.array_buffer),
            gl::ELEMENT_ARRAY_BUFFER => Ok(&mut self.element_buffer),
            _ => Err(format!("buffer target {target:#x} isn't ARRAY_BUFFER or ELEMENT_ARRAY_BUFFER")),
        }
    }

    pub fn create_buffer(&mut self) -> u32 {
        let mut name = 0;
        unsafe { (self.gl.gen_buffers)(1, &mut name) };
        self.add(Kind::Buffer, name)
    }

    pub fn bind_buffer(&mut self, target: u32, handle: u32) -> Result<(), String> {
        let name = self.object(handle, Kind::Buffer)?;
        *self.binding(target)? = name;
        unsafe { (self.gl.bind_buffer)(target, name) };
        Ok(())
    }

    pub fn buffer_data(&mut self, target: u32, data: &[u8], usage: u32) -> Result<(), String> {
        if *self.binding(target)? == 0 {
            return Err("buffer_data needs a bound buffer".into());
        }
        unsafe { (self.gl.buffer_data)(target, data.len() as isize, data.as_ptr().cast(), usage) };
        Ok(())
    }

    /// Overwrites part of the bound buffer. GL refuses writes past its end.
    pub fn buffer_sub_data(&mut self, target: u32, offset: u32, data: &[u8]) -> Result<(), String> {
        if *self.binding(target)? == 0 {
            return Err("buffer_sub_data needs a bound buffer".into());
        }
        unsafe { (self.gl.buffer_sub_data)(target, offset as isize, data.len() as isize, data.as_ptr().cast()) };
        Ok(())
    }

    pub fn create_texture(&mut self) -> u32 {
        let mut name = 0;
        unsafe { (self.gl.gen_textures)(1, &mut name) };
        self.add(Kind::Texture, name)
    }

    /// Picks the unit `bind_texture` binds to, as `TEXTURE0 + n`.
    pub fn active_texture(&mut self, unit: u32) -> Result<(), String> {
        let index = unit.wrapping_sub(gl::TEXTURE0) as usize;
        if index >= self.textures.len() {
            return Err(format!("texture unit {unit:#x} isn't TEXTURE0 to TEXTURE{}", self.textures.len() - 1));
        }
        unsafe { (self.gl.active_texture)(unit) };
        self.unit = index;
        Ok(())
    }

    pub fn bind_texture(&mut self, target: u32, handle: u32) -> Result<(), String> {
        texture_target(target)?;
        let name = self.object(handle, Kind::Texture)?;
        unsafe { (self.gl.bind_texture)(target, name) };
        self.textures[self.unit] = name;
        Ok(())
    }

    /// Fills the bound texture. Empty `data` leaves the pixels undefined, for a render target.
    /// Otherwise `data` holds exactly `width * height` tightly packed pixels.
    pub fn tex_image_2d(
        &mut self, target: u32, level: i32, format: u32, width: i32, height: i32, kind: u32, data: &[u8],
    ) -> Result<(), String> {
        self.bound_texture(target, "tex_image_2d")?;
        let pixel = match (format, kind) {
            (gl::RGBA, gl::UNSIGNED_BYTE) => 4,
            (gl::RGB, gl::UNSIGNED_BYTE) => 3,
            (gl::LUMINANCE_ALPHA, gl::UNSIGNED_BYTE) => 2,
            (gl::LUMINANCE | gl::ALPHA, gl::UNSIGNED_BYTE) => 1,
            (gl::RGB, gl::UNSIGNED_SHORT_5_6_5) => 2,
            (gl::RGBA, gl::UNSIGNED_SHORT_4_4_4_4 | gl::UNSIGNED_SHORT_5_5_5_1) => 2,
            _ => return Err(format!("tex_image_2d doesn't take format {format:#x} with type {kind:#x}")),
        };
        if width < 0 || height < 0 {
            return Err(format!("tex_image_2d got a {width} x {height} image"));
        }
        let size = width as u64 * height as u64 * pixel;
        if !data.is_empty() && data.len() as u64 != size {
            return Err(format!("tex_image_2d needs {size} bytes for {width} x {height}, got {}", data.len()));
        }
        let pixels = if data.is_empty() { std::ptr::null() } else { data.as_ptr().cast() };
        unsafe {
            (self.gl.pixel_storei)(gl::UNPACK_ALIGNMENT, 1);
            (self.gl.tex_image_2d)(target, level, format as i32, width, height, 0, format, kind, pixels);
        }
        Ok(())
    }

    pub fn tex_parameteri(&mut self, target: u32, name: u32, value: i32) -> Result<(), String> {
        self.bound_texture(target, "tex_parameteri")?;
        unsafe { (self.gl.tex_parameteri)(target, name, value) };
        Ok(())
    }

    fn bound_texture(&self, target: u32, call: &str) -> Result<(), String> {
        texture_target(target)?;
        match self.textures[self.unit] {
            0 => Err(format!("{call} needs a bound texture")),
            _ => Ok(()),
        }
    }

    pub fn create_framebuffer(&mut self) -> u32 {
        let mut name = 0;
        unsafe { (self.gl.gen_framebuffers)(1, &mut name) };
        self.add(Kind::Framebuffer, name)
    }

    /// Binds one of the game's framebuffers, or RetroArch's for handle 0.
    pub fn bind_framebuffer(&mut self, target: u32, handle: u32) -> Result<(), String> {
        framebuffer_target(target)?;
        let name = self.object(handle, Kind::Framebuffer)?;
        unsafe { (self.gl.bind_framebuffer)(target, if name == 0 { self.screen } else { name }) };
        self.framebuffer = name;
        Ok(())
    }

    pub fn framebuffer_texture_2d(
        &self, target: u32, attachment: u32, texture_target: u32, texture: u32, level: i32,
    ) -> Result<(), String> {
        self.own_framebuffer(target, "framebuffer_texture_2d")?;
        self::texture_target(texture_target)?;
        let texture = self.object(texture, Kind::Texture)?;
        unsafe { (self.gl.framebuffer_texture_2d)(target, attachment, texture_target, texture, level) };
        Ok(())
    }

    pub fn framebuffer_renderbuffer(
        &self, target: u32, attachment: u32, renderbuffer_target: u32, renderbuffer: u32,
    ) -> Result<(), String> {
        self.own_framebuffer(target, "framebuffer_renderbuffer")?;
        self::renderbuffer_target(renderbuffer_target)?;
        let renderbuffer = self.object(renderbuffer, Kind::Renderbuffer)?;
        unsafe { (self.gl.framebuffer_renderbuffer)(target, attachment, renderbuffer_target, renderbuffer) };
        Ok(())
    }

    pub fn check_framebuffer_status(&self, target: u32) -> Result<u32, String> {
        framebuffer_target(target)?;
        Ok(unsafe { (self.gl.check_framebuffer_status)(target) })
    }

    /// Attachments may only change on the game's framebuffers, never on RetroArch's.
    fn own_framebuffer(&self, target: u32, call: &str) -> Result<(), String> {
        framebuffer_target(target)?;
        match self.framebuffer {
            0 => Err(format!("{call} needs a bound framebuffer")),
            _ => Ok(()),
        }
    }

    pub fn create_renderbuffer(&mut self) -> u32 {
        let mut name = 0;
        unsafe { (self.gl.gen_renderbuffers)(1, &mut name) };
        self.add(Kind::Renderbuffer, name)
    }

    pub fn bind_renderbuffer(&mut self, target: u32, handle: u32) -> Result<(), String> {
        renderbuffer_target(target)?;
        let name = self.object(handle, Kind::Renderbuffer)?;
        unsafe { (self.gl.bind_renderbuffer)(target, name) };
        self.renderbuffer = name;
        Ok(())
    }

    pub fn renderbuffer_storage(&self, target: u32, format: u32, width: i32, height: i32) -> Result<(), String> {
        renderbuffer_target(target)?;
        if self.renderbuffer == 0 {
            return Err("renderbuffer_storage needs a bound renderbuffer".into());
        }
        unsafe { (self.gl.renderbuffer_storage)(target, format, width, height) };
        Ok(())
    }

    /// Compiles a shader. A compile error stops the game with the first line of GL's log and
    /// writes the whole log to RetroArch's.
    pub fn create_shader(&mut self, kind: u32, source: &[u8]) -> Result<u32, String> {
        let label = match kind {
            gl::VERTEX_SHADER => "vertex shader",
            gl::FRAGMENT_SHADER => "fragment shader",
            _ => return Err(format!("shader kind {kind:#x} isn't VERTEX_SHADER or FRAGMENT_SHADER")),
        };
        let gl = &self.gl;
        let name = unsafe { (gl.create_shader)(kind) };
        let mut status = 0;
        unsafe {
            (gl.shader_source)(name, 1, &source.as_ptr().cast::<c_char>(), &(source.len() as i32));
            (gl.compile_shader)(name);
            (gl.get_shaderiv)(name, gl::COMPILE_STATUS, &mut status);
        }
        if status == 0 {
            let log = info_log(|size, length, text| unsafe { (gl.get_shader_info_log)(name, size, length, text) });
            unsafe { (gl.delete_shader)(name) };
            return Err(failure(label, &log));
        }
        Ok(self.add(Kind::Shader, name))
    }

    pub fn create_program(&mut self, vertex: u32, fragment: u32) -> Result<u32, String> {
        let (vertex, fragment) = (self.object(vertex, Kind::Shader)?, self.object(fragment, Kind::Shader)?);
        let gl = &self.gl;
        let name = unsafe { (gl.create_program)() };
        let mut status = 0;
        unsafe {
            (gl.attach_shader)(name, vertex);
            (gl.attach_shader)(name, fragment);
            (gl.link_program)(name);
            (gl.get_programiv)(name, gl::LINK_STATUS, &mut status);
        }
        if status == 0 {
            let log = info_log(|size, length, text| unsafe { (gl.get_program_info_log)(name, size, length, text) });
            unsafe { (gl.delete_program)(name) };
            return Err(failure("program link", &log));
        }
        Ok(self.add(Kind::Program, name))
    }

    pub fn use_program(&self, handle: u32) -> Result<(), String> {
        let name = self.object(handle, Kind::Program)?;
        unsafe { (self.gl.use_program)(name) };
        Ok(())
    }

    /// The attribute's index, or -1 if the program doesn't use it.
    pub fn attrib_location(&self, program: u32, name: &[u8]) -> Result<i32, String> {
        let (program, name) = (self.object(program, Kind::Program)?, c_name(name)?);
        Ok(unsafe { (self.gl.get_attrib_location)(program, name.as_ptr()) })
    }

    /// The uniform's location, or -1 if the program doesn't use it. GL ignores sets to -1.
    pub fn uniform_location(&self, program: u32, name: &[u8]) -> Result<i32, String> {
        let (program, name) = (self.object(program, Kind::Program)?, c_name(name)?);
        Ok(unsafe { (self.gl.get_uniform_location)(program, name.as_ptr()) })
    }

    /// Reads attribute `index` from the bound array buffer, starting `offset` bytes in, and turns
    /// the attribute on. There's no separate enable, so an enabled attribute always reads a buffer.
    pub fn vertex_attrib_pointer(
        &self, index: u32, size: i32, kind: u32, normalized: bool, stride: i32, offset: u32,
    ) -> Result<(), String> {
        self.attribute(index)?;
        if self.array_buffer == 0 {
            return Err("vertex_attrib_pointer needs a bound ARRAY_BUFFER".into());
        }
        unsafe {
            (self.gl.vertex_attrib_pointer)(index, size, kind, normalized as u8, stride, offset as usize as *const c_void);
            (self.gl.enable_vertex_attrib_array)(index);
        }
        Ok(())
    }

    pub fn disable_vertex_attrib_array(&self, index: u32) -> Result<(), String> {
        self.attribute(index)?;
        unsafe { (self.gl.disable_vertex_attrib_array)(index) };
        Ok(())
    }

    /// The value a turned-off attribute reads in every vertex.
    pub fn vertex_attrib4f(&self, index: u32, value: [f32; 4]) -> Result<(), String> {
        self.attribute(index)?;
        let [x, y, z, w] = value;
        unsafe { (self.gl.vertex_attrib4f)(index, x, y, z, w) };
        Ok(())
    }

    /// Sets a uniform, or an array of them, from floats: `components` per value, 1 to 4.
    pub fn uniformfv(&self, location: i32, components: u32, data: &[u8]) -> Result<(), String> {
        let count = uniform_count("uniformfv", components, data)?;
        let set = [self.gl.uniform1fv, self.gl.uniform2fv, self.gl.uniform3fv, self.gl.uniform4fv];
        unsafe { set[components as usize - 1](location, count, data.as_ptr().cast()) };
        Ok(())
    }

    /// Like `uniformfv` with 32-bit integers, which also pick a sampler's texture unit.
    pub fn uniformiv(&self, location: i32, components: u32, data: &[u8]) -> Result<(), String> {
        let count = uniform_count("uniformiv", components, data)?;
        let set = [self.gl.uniform1iv, self.gl.uniform2iv, self.gl.uniform3iv, self.gl.uniform4iv];
        unsafe { set[components as usize - 1](location, count, data.as_ptr().cast()) };
        Ok(())
    }

    fn attribute(&self, index: u32) -> Result<(), String> {
        match index < self.max_attributes {
            true => Ok(()),
            false => Err(format!("attribute {} is out of range", index as i32)),
        }
    }

    pub fn set_capability(&self, capability: u32, on: bool) -> Result<(), String> {
        if !GAME_CAPABILITIES.contains(&capability) {
            return Err(format!("capability {capability:#x} isn't BLEND, CULL_FACE or DEPTH_TEST"));
        }
        unsafe { (if on { self.gl.enable } else { self.gl.disable })(capability) };
        Ok(())
    }

    /// Draws with indices read from the bound element buffer, starting `offset` bytes in.
    pub fn draw_elements(&self, mode: u32, count: i32, kind: u32, offset: u32) -> Result<(), String> {
        if self.element_buffer == 0 {
            return Err("draw_elements needs a bound ELEMENT_ARRAY_BUFFER".into());
        }
        unsafe { (self.gl.draw_elements)(mode, count, kind, offset as usize as *const c_void) };
        Ok(())
    }
}

fn texture_target(target: u32) -> Result<(), String> {
    match target {
        gl::TEXTURE_2D => Ok(()),
        _ => Err(format!("texture target {target:#x} isn't TEXTURE_2D")),
    }
}

fn framebuffer_target(target: u32) -> Result<(), String> {
    match target {
        gl::FRAMEBUFFER => Ok(()),
        _ => Err(format!("framebuffer target {target:#x} isn't FRAMEBUFFER")),
    }
}

fn renderbuffer_target(target: u32) -> Result<(), String> {
    match target {
        gl::RENDERBUFFER => Ok(()),
        _ => Err(format!("renderbuffer target {target:#x} isn't RENDERBUFFER")),
    }
}

/// How many values of `components` 4-byte numbers `data` holds. At least one, with none left over.
fn uniform_count(call: &str, components: u32, data: &[u8]) -> Result<i32, String> {
    let size = 4 * components as usize;
    if !(1..=4).contains(&components) || data.is_empty() || data.len() % size != 0 {
        return Err(format!("{call} needs whole values of 1 to 4 numbers, got {components} per value in {} bytes", data.len()));
    }
    Ok((data.len() / size) as i32)
}

fn c_name(name: &[u8]) -> Result<CString, String> {
    CString::new(name).map_err(|_| "a name contains a NUL byte".into())
}

fn info_log(read: impl FnOnce(i32, *mut i32, *mut c_char)) -> String {
    let mut text = [0u8; 2048];
    let mut length = 0;
    read(text.len() as i32, &mut length, text.as_mut_ptr().cast());
    String::from_utf8_lossy(&text[..length.clamp(0, text.len() as i32) as usize]).into_owned()
}

/// Logs GL's whole message and returns its first line for the game's error, since RetroArch's
/// on-screen message only fits one line.
fn failure(what: &str, log: &str) -> String {
    crate::log(crate::libretro::LOG_ERROR, &format!("The {what} failed:\n{log}"));
    format!("{what} failed: {}", log.lines().find(|line| !line.trim().is_empty()).unwrap_or("no log"))
}
