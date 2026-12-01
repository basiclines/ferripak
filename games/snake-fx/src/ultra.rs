use std::f32::consts::TAU;
use std::ffi::CString;

use raylib::*;
use snake_ecs::{GRID, PALETTES, Palette, Segment, Snake};

use super::{Bloom, Particle, linear, pass, text, text_right, ultra_shaders};

const UP: Vector3 = vec3(0.0, 1.0, 0.0);
const DARK: Color = Color::hex(0x18232e);
const STEEL: Color = Color::hex(0x718794);
const CERAMIC: Color = Color::hex(0xc3d3d9);
const BACKGROUND: Color = Color::hex(0x080f19);

pub struct Ultra {
    shader: Shader,
    surface: i32,
    mirror: i32,
    eye: i32,
    pill_position: i32,
    pill_light: i32,
    shell: Model,
    sphere: Model,
    ring: Model,
    bolt: Model,
    floor: Model,
    shadow: Model,
    pub grade: Shader,
    texel: i32,
}

impl Ultra {
    pub fn new() -> Self {
        let shader = LoadShaderFromMemory(Some(ultra_shaders::VERTEX), ultra_shaders::LIT);
        let white = load_texture_rgba(1, 1, &[255; 4], 1);
        let model = |mesh| {
            let mut model = LoadModelFromMesh(mesh);
            model.set_shader(shader);
            model.set_texture(MATERIAL_MAP_SPECULAR, white);
            model
        };
        let shadow_shader = LoadShaderFromMemory(Some(ultra_shaders::VERTEX), ultra_shaders::SHADOW);
        SetShaderValue(shadow_shader, GetShaderLocation(shadow_shader, c"mirror"), &1.0f32);
        let mut shadow = LoadModelFromMesh(GenMeshPlane(1.0, 1.0, 1, 1));
        shadow.set_shader(shadow_shader);
        let grade = LoadShaderFromMemory(None, ultra_shaders::FINISH);
        Self {
            surface: GetShaderLocation(shader, c"surface"),
            mirror: GetShaderLocation(shader, c"mirror"),
            eye: GetShaderLocation(shader, c"eye"),
            pill_position: GetShaderLocation(shader, c"pillPosition"),
            pill_light: GetShaderLocation(shader, c"pillLight"),
            shader,
            shell: model(rounded_box()),
            sphere: model(GenMeshSphere(0.5, 24, 40)),
            ring: model(torus()),
            bolt: model(GenMeshCylinder(0.5, 0.2, 6)),
            floor: model(GenMeshPlane(GRID as f32, GRID as f32, 1, 1)),
            shadow,
            texel: GetShaderLocation(grade, c"texel"),
            grade,
        }
    }

    pub fn prepare(
        &mut self,
        snake: &Snake,
        segments: &[Segment],
        camera: Camera3D,
        frame: u32,
        reflection: &Bloom,
        blur_pass: (Shader, i32),
    ) {
        let (blur, direction) = blur_pass;
        let colors = &PALETTES[snake.palette];
        let [_, _, _, _, x, y, z, ..] = snake.header(segments.len());
        SetShaderValue(
            self.shader,
            self.eye,
            &[camera.position.x, camera.position.y, camera.position.z],
        );
        SetShaderValue(self.shader, self.pill_position, &[x, y + 0.3, z]);
        SetShaderValue(self.shader, self.pill_light, &linear(colors.pill));
        SetShaderValue(self.shader, self.mirror, &-1.0f32);
        SetShaderValue(
            self.grade,
            self.texel,
            &[1.0 / screen_width() as f32, 1.0 / screen_height() as f32],
        );
        self.floor.set_texture(MATERIAL_MAP_SPECULAR, reflection.a.texture);

        BeginTextureMode(reflection.a);
        ClearBackground(BACKGROUND);
        BeginMode3D(camera);
        rlDisableBackfaceCulling();
        rlPushMatrix();
        rlScalef(1.0, -1.0, 1.0);
        self.objects(snake, segments, colors, frame);
        rlPopMatrix();
        rlEnableBackfaceCulling();
        EndMode3D();
        EndTextureMode();
        SetShaderValue(self.shader, self.mirror, &1.0f32);

        // Reuse the bloom targets: the floor consumes the reflection before the bloom overwrites it.
        SetShaderValue(blur, direction, &[2.5 / reflection.a.texture.width as f32, 0.0]);
        pass(reflection.b, blur, reflection.a.texture);
        SetShaderValue(blur, direction, &[0.0, 2.5 / reflection.a.texture.height as f32]);
        pass(reflection.a, blur, reflection.b.texture);
    }

    fn material(&self, metal: f32, roughness: f32, emission: f32, floor: bool) {
        SetShaderValue(
            self.shader,
            self.surface,
            &[metal, roughness, emission, if floor { 1.0 } else { 0.0 }],
        );
    }

    fn block(&self, at: Vector3, size: Vector3, color: Color) {
        DrawModelEx(self.shell, at, UP, 0.0, size, color);
    }

    pub fn draw(&self, snake: &Snake, segments: &[Segment], camera: Camera3D, frame: u32, particles: &[Particle]) {
        let colors = &PALETTES[snake.palette];
        ClearBackground(BACKGROUND);
        BeginMode3D(camera);
        self.material(0.15, 0.85, 0.0, false);
        self.block(vec3(0.0, -1.12, 0.0), vec3(160.0, 0.2, 160.0), Color::hex(0x111d29));
        self.material(0.75, 0.3, 0.0, false);
        self.block(vec3(0.0, -0.52, 0.0), vec3(13.45, 0.9, 13.45), DARK);
        self.block(vec3(0.0, -0.14, 0.0), vec3(13.05, 0.2, 13.05), STEEL);
        self.material(0.55, 0.38, 0.0, true);
        DrawModel(self.floor, vec3(0.0, 0.006, 0.0), 1.0, Color::hex(0x344653));

        self.material(0.7, 0.25, 0.0, false);
        for side in [-1.0, 1.0] {
            self.block(vec3(side * 6.24, 0.03, 0.0), vec3(0.34, 0.18, 12.8), STEEL);
            self.block(vec3(0.0, 0.03, side * 6.24), vec3(12.8, 0.18, 0.34), STEEL);
        }
        self.material(0.2, 0.35, 2.5, false);
        for side in [-1.0, 1.0] {
            self.block(
                vec3(side * 6.12, 0.135, 0.0),
                vec3(0.035, 0.025, 11.6),
                Color::hex(colors.snake),
            );
            self.block(
                vec3(0.0, 0.135, side * 6.12),
                vec3(11.6, 0.025, 0.035),
                Color::hex(colors.snake),
            );
        }
        self.material(0.85, 0.21, 0.0, false);
        let corner = GRID as f32 * 0.5 + 0.28;
        for x in [-corner, corner] {
            for z in [-corner, corner] {
                DrawModel(self.bolt, vec3(x, 0.1, z), 0.24, DARK);
                self.block(vec3(x, 0.153, z), vec3(0.1, 0.02, 0.025), STEEL);
            }
        }

        rlDisableDepthMask();
        for segment in segments {
            let [x, _, z, ..] = snake.pose(segment);
            DrawModelEx(
                self.shadow,
                vec3(x + 0.1, 0.012, z - 0.07),
                UP,
                0.0,
                vec3(1.7, 1.0, 1.5),
                Color { a: 165, ..Color::BLACK },
            );
        }
        let [_, _, _, _, x, _, z, ..] = snake.header(segments.len());
        DrawModelEx(
            self.shadow,
            vec3(x + 0.12, 0.013, z),
            UP,
            0.0,
            vec3(1.8, 1.0, 1.8),
            Color { a: 120, ..Color::BLACK },
        );
        rlEnableDepthMask();
        self.objects(snake, segments, colors, frame);
        self.material(0.15, 0.3, 5.0, false);
        for particle in particles {
            let [x, y, z] = particle.at;
            DrawModel(
                self.sphere,
                vec3(x, y, z),
                particle.life * 0.1,
                Color::hex(particle.color),
            );
        }
        EndMode3D();
    }

    fn objects(&self, snake: &Snake, segments: &[Segment], colors: &Palette, frame: u32) {
        let t = frame as f32 / 60.0;
        for segment in segments {
            let [x, _, z, tilt, _, ..] = snake.pose(segment);
            let dx = (segment.x - segment.px + GRID / 2).rem_euclid(GRID) - GRID / 2;
            let dz = (segment.z - segment.pz + GRID / 2).rem_euclid(GRID) - GRID / 2;
            let (dx, dz) = if dx == 0 && dz == 0 { snake.dir } else { (dx, dz) };
            let yaw = (-(dz as f32)).atan2(dx as f32).to_degrees();
            let head = segment.index == 0;
            rlPushMatrix();
            rlTranslatef(x, 0.3 + (t * 3.0 - segment.index as f32 * 0.6).sin() * 0.015, z);
            rlRotatef(yaw, 0.0, 1.0, 0.0);
            rlRotatef(tilt.to_degrees() * 0.2, 1.0, 0.0, 0.0);
            self.material(0.8, 0.29, 0.0, false);
            self.block(vec3(0.0, -0.16, 0.0), vec3(0.77, 0.16, 0.53), DARK);
            DrawModelEx(
                self.ring,
                vec3(-0.43, -0.03, 0.0),
                vec3(0.0, 0.0, 1.0),
                90.0,
                vec3(0.26, 0.26, 0.26),
                STEEL,
            );
            self.material(0.45, 0.24, 0.0, false);
            self.block(
                Vector3::default(),
                if head {
                    vec3(0.98, 0.44, 0.74)
                } else {
                    vec3(0.88, 0.34, 0.67)
                },
                if head { CERAMIC } else { STEEL },
            );
            self.material(0.35, 0.3, 0.0, false);
            let top = if head { 0.21 } else { 0.17 };
            self.block(
                vec3(-0.07, top, 0.0),
                vec3(0.61, 0.08, 0.54),
                if head { CERAMIC } else { Color::hex(0x41586b) },
            );
            self.material(0.9, 0.17, 0.0, false);
            if head {
                self.block(vec3(0.46, 0.03, 0.0), vec3(0.16, 0.2, 0.63), DARK);
                self.block(vec3(0.34, 0.22, 0.0), vec3(0.22, 0.04, 0.55), DARK);
            }
            for side in [-1.0, 1.0] {
                self.material(0.65, 0.38, 0.0, false);
                for vent in [-0.16, -0.04, 0.08] {
                    let width = if head { 0.37 } else { 0.335 };
                    self.block(vec3(vent, 0.0, side * width), vec3(0.05, 0.15, 0.03), DARK);
                }
                self.material(0.1, 0.25, 3.5, false);
                if head {
                    self.block(
                        vec3(0.545, 0.05, side * 0.19),
                        vec3(0.025, 0.07, 0.14),
                        Color::hex(colors.snake),
                    );
                }
                self.block(
                    vec3(-0.13, 0.1, side * if head { 0.382 } else { 0.347 }),
                    vec3(0.37, 0.025, 0.018),
                    Color::hex(colors.snake),
                );
            }
            self.material(0.1, 0.25, 2.0, false);
            self.block(
                vec3(-0.17, top + 0.046, 0.0),
                vec3(0.05, 0.015, 0.42),
                Color::hex(colors.snake),
            );
            rlPopMatrix();
        }
        let [_, _, _, _, x, y, z, spin, ..] = snake.header(segments.len());
        let at = vec3(x, y + 0.28, z);
        self.material(0.05, 0.15, 4.0, false);
        DrawModel(self.sphere, at, 0.52 + (t * 3.0).sin() * 0.025, Color::hex(colors.pill));
        self.material(0.85, 0.2, 0.0, false);
        DrawModelEx(
            self.ring,
            at,
            vec3(1.0, 0.3, 0.0),
            spin.to_degrees(),
            vec3(0.43, 0.43, 0.43),
            CERAMIC,
        );
        DrawModelEx(
            self.ring,
            at,
            vec3(0.2, 0.0, 1.0),
            -spin.to_degrees() + 65.0,
            vec3(0.53, 0.53, 0.53),
            STEEL,
        );
        self.material(0.1, 0.2, 1.5, false);
        for i in 0..6 {
            let angle = t + i as f32 * TAU / 6.0;
            DrawModel(
                self.sphere,
                vec3(x + angle.cos() * 0.57, y + 0.28, z + angle.sin() * 0.57),
                0.065,
                Color::hex(colors.pill),
            );
        }
    }
}

fn rounded_box() -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut texcoords = Vec::new();
    let mut indices = Vec::new();
    let steps = 12;
    for (n, u, v) in [
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ] {
        let base = (positions.len() / 3) as u16;
        for y in 0..=steps {
            for x in 0..=steps {
                let uv = [x as f32 / steps as f32, y as f32 / steps as f32];
                let p: [f32; 3] = std::array::from_fn(|i| n[i] * 0.5 + u[i] * (uv[0] - 0.5) + v[i] * (uv[1] - 0.5));
                let inner = p.map(|a| a.clamp(-0.35, 0.35));
                let d: [f32; 3] = std::array::from_fn(|i| p[i] - inner[i]);
                let length = d.iter().map(|a| a * a).sum::<f32>().sqrt();
                for i in 0..3 {
                    normals.push(d[i] / length);
                    positions.push(inner[i] + d[i] / length * 0.15);
                }
                texcoords.extend_from_slice(&uv);
                if x < steps && y < steps {
                    let a = base + (y * (steps + 1) + x) as u16;
                    let b = a + steps as u16 + 1;
                    indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
    }
    upload_mesh(&positions, &normals, &texcoords, None, Some(&indices))
}

fn torus() -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut texcoords = Vec::new();
    let mut indices = Vec::new();
    for ring in 0..=64 {
        let u = ring as f32 / 64.0 * TAU;
        for side in 0..=12 {
            let v = side as f32 / 12.0 * TAU;
            let radius = 1.0 + 0.085 * v.cos();
            positions.extend_from_slice(&[radius * u.cos(), 0.085 * v.sin(), -radius * u.sin()]);
            normals.extend_from_slice(&[v.cos() * u.cos(), v.sin(), -v.cos() * u.sin()]);
            texcoords.extend_from_slice(&[ring as f32 / 64.0, side as f32 / 12.0]);
            if ring < 64 && side < 12 {
                let a = (ring * 13 + side) as u16;
                let b = a + 13;
                indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
            }
        }
    }
    upload_mesh(&positions, &normals, &texcoords, None, Some(&indices))
}

pub fn hud(snake: &Snake) {
    let accent = Color::hex(PALETTES[snake.palette].snake);
    DrawRectangle(20, 12, 3, 34, accent);
    text("SNAKE", 32, 11, 22);
    text("PRECISION / ARCADE", 33, 36, 7);
    text_right(&format!("{:02} / SCORE", snake.score), 15, 16);
    text_right(&format!("PERSONAL BEST  {:02}", snake.best), 36, 7);
    DrawLine(20, 323, 620, 323, Color { a: 70, ..accent });
    text("D-PAD / STEER    A / RESTART    SELECT / FX", 20, 337, 7);
    let label = format!("{} x {} / ULTRA", screen_width(), screen_height());
    text_right(&label, 337, 7);
    if !snake.moving {
        let prompt = CString::new("PRESS A DIRECTION TO BEGIN").unwrap();
        let width = MeasureText(&prompt, 9);
        text("PRESS A DIRECTION TO BEGIN", (SCREEN_WIDTH - width) / 2, 304, 9);
    }
}
