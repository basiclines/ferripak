//! Static batched 3D world geometry built from a Slipstream `Track` seed:
//! road asphalt, markings, barriers, ground plane, procedural biome landmarks and sky backdrop.

use std::f32::consts::TAU;

use raylib::*;
use slipstream_ecs::{
    Biome, VEHICLE_SCALE, hash, offset_path, road_edges,
    track::{Track, Vec2},
};

/// 100 Slipstream world units = 1.0 raylib 3D unit.
pub const SCALE: f32 = 0.01;

pub fn to_world(p: Vec2, height: f32) -> Vector3 {
    vec3(p.x * SCALE, height * SCALE, p.y * SCALE)
}

#[derive(Default)]
pub struct MeshBuilder {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub texcoords: Vec<f32>,
    pub colors: Vec<u8>,
    pub indices: Vec<u16>,
}

impl MeshBuilder {
    pub fn push_vertex(&mut self, pos: Vector3, normal: Vector3, uv: [f32; 2], color: [u8; 4]) -> u16 {
        let idx = (self.positions.len() / 3) as u16;
        self.positions.extend_from_slice(&[pos.x, pos.y, pos.z]);
        self.normals.extend_from_slice(&[normal.x, normal.y, normal.z]);
        self.texcoords.extend_from_slice(&uv);
        self.colors.extend_from_slice(&color);
        idx
    }

    pub fn push_tri(
        &mut self,
        a: (Vector3, [f32; 2]),
        b: (Vector3, [f32; 2]),
        c: (Vector3, [f32; 2]),
        normal: Vector3,
        color: [u8; 4],
    ) {
        if self.positions.len() / 3 + 3 > 65_000 {
            return;
        }
        let i0 = self.push_vertex(a.0, normal, a.1, color);
        let i1 = self.push_vertex(b.0, normal, b.1, color);
        let i2 = self.push_vertex(c.0, normal, c.1, color);
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    pub fn push_quad(
        &mut self,
        p0: (Vector3, [f32; 2]),
        p1: (Vector3, [f32; 2]),
        p2: (Vector3, [f32; 2]),
        p3: (Vector3, [f32; 2]),
        normal: Vector3,
        color: [u8; 4],
    ) {
        if self.positions.len() / 3 + 4 > 65_000 {
            return;
        }
        let i0 = self.push_vertex(p0.0, normal, p0.1, color);
        let i1 = self.push_vertex(p1.0, normal, p1.1, color);
        let i2 = self.push_vertex(p2.0, normal, p2.1, color);
        let i3 = self.push_vertex(p3.0, normal, p3.1, color);
        self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
    }

    pub fn build_model(self, shader: Shader, texture: Option<Texture>) -> Option<Model> {
        if self.indices.is_empty() {
            return None;
        }
        let mesh = upload_mesh(
            &self.positions,
            &self.normals,
            &self.texcoords,
            Some(&self.colors),
            Some(&self.indices),
        );
        let mut model = LoadModelFromMesh(mesh);
        model.set_shader(shader);
        if let Some(tex) = texture {
            model.set_texture(MATERIAL_MAP_DIFFUSE, tex);
        }
        Some(model)
    }
}

pub struct Materials {
    pub asphalt: Texture,
    pub sandstone: Texture,
    pub sand: Texture,
    pub titanium: Texture,
}

impl Materials {
    pub fn load() -> Self {
        const RAW: &[u8] = include_bytes!("../assets/materials.bin");
        const TILE_BYTES: usize = 128 * 128 * 3;
        let load_tile = |i: usize| {
            let slice = &RAW[i * TILE_BYTES..(i + 1) * TILE_BYTES];
            let tex = load_texture_rgb(128, 128, slice, 1);
            SetTextureFilter(tex, TEXTURE_FILTER_BILINEAR);
            SetTextureWrap(tex, TEXTURE_WRAP_REPEAT);
            tex
        };
        Self {
            asphalt: load_tile(0),
            sandstone: load_tile(1),
            sand: load_tile(2),
            titanium: load_tile(3),
        }
    }
}

#[derive(Clone, Copy)]
pub enum DynamicPropKind {
    Turbine,
    Relay,
    Array,
    Habitat,
}

#[derive(Clone, Copy)]
pub struct DynamicProp {
    pub position: Vec2,
    pub radius: f32,
    pub height: f32,
    pub angle: f32,
    pub kind: DynamicPropKind,
}

pub struct BiomePalette {
    pub sky_top: Color,
    pub sky_horizon: [f32; 3],
    pub ground_tint: [u8; 4],
    pub apron: [u8; 4],
    pub rock: [u8; 4],
    pub rock_cap: [u8; 4],
    pub planet_color: Color,
    pub planet_pos: Vector3,
    pub planet_radius: f32,
    pub fog_range: [f32; 2],
}

pub fn biome_palette(biome: Biome) -> BiomePalette {
    match biome {
        Biome::Ocean => BiomePalette {
            sky_top: Color { r: 22, g: 64, b: 108, a: 255 },
            sky_horizon: [148.0 / 255.0, 188.0 / 255.0, 202.0 / 255.0],
            ground_tint: [14, 78, 108, 255],
            apron: [34, 64, 77, 255],
            rock: [66, 98, 104, 255],
            rock_cap: [77, 121, 92, 255],
            planet_color: Color { r: 195, g: 214, b: 222, a: 255 },
            planet_pos: vec3(140.0, 72.0, -180.0),
            planet_radius: 16.0,
            fog_range: [34.0, 155.0],
        },
        Biome::Desert => BiomePalette {
            sky_top: Color { r: 91, g: 115, b: 139, a: 255 },
            sky_horizon: [219.0 / 255.0, 190.0 / 255.0, 155.0 / 255.0],
            ground_tint: [214, 178, 132, 255],
            apron: [134, 98, 76, 255],
            rock: [176, 98, 68, 255],
            rock_cap: [204, 126, 86, 255],
            planet_color: Color { r: 226, g: 170, b: 138, a: 255 },
            planet_pos: vec3(-150.0, 76.0, -165.0),
            planet_radius: 26.0,
            fog_range: [24.0, 135.0],
        },
        Biome::Orbit => BiomePalette {
            sky_top: Color { r: 5, g: 8, b: 22, a: 255 },
            sky_horizon: [16.0 / 255.0, 24.0 / 255.0, 46.0 / 255.0],
            ground_tint: [0, 0, 0, 0],
            apron: [38, 48, 69, 255],
            rock: [104, 108, 132, 255],
            rock_cap: [130, 136, 158, 255],
            planet_color: Color { r: 44, g: 118, b: 166, a: 255 },
            planet_pos: vec3(120.0, -45.0, -170.0),
            planet_radius: 82.0,
            fog_range: [30.0, 165.0],
        },
    }
}

pub struct SceneryChunk {
    pub center: Vector3,
    pub radius: f32,
    pub stone: Option<Model>,
    pub metal: Option<Model>,
}

pub struct WorldMeshes {
    pub seed: u64,
    pub biome: Biome,
    pub sky_dome: Option<Model>,
    pub stars_model: Option<Model>,
    pub ground: Option<Model>,
    pub asphalt: Option<Model>,
    pub markings: Option<Model>,
    pub barriers: Option<Model>,
    pub barrier_trim: Option<Model>,
    pub boost_pads: Option<Model>,
    pub scenery_chunks: Vec<SceneryChunk>,
    pub dynamic_props: Vec<DynamicProp>,
}

impl WorldMeshes {
    pub fn unload(self) {
        for model in [
            self.sky_dome,
            self.stars_model,
            self.ground,
            self.asphalt,
            self.markings,
            self.barriers,
            self.barrier_trim,
            self.boost_pads,
        ]
        .into_iter()
        .flatten()
        {
            UnloadModel(model);
        }
        for c in self.scenery_chunks {
            if let Some(m) = c.stone {
                UnloadModel(m);
            }
            if let Some(m) = c.metal {
                UnloadModel(m);
            }
        }
    }

    pub fn build(track: &Track, shader: Shader, mats: &Materials) -> Self {
        let biome = track.biome();
        let pal = biome_palette(biome);
        let width = track.width;
        let up = vec3(0.0, 1.0, 0.0);

        // 1. Subdivided ground grid (Ocean or Desert) so vertex fog stays exact right up to camera.
        let ground = if biome != Biome::Orbit {
            let (minx, miny, maxx, maxy) = track.bounds();
            let pad = 22_000.0;
            let x0 = (minx - pad) * SCALE;
            let x1 = (maxx + pad) * SCALE;
            let z0 = (miny - pad) * SCALE;
            let z1 = (maxy + pad) * SCALE;
            let tile = if biome == Biome::Ocean { 18.0 } else { 12.0 };
            let grid = 16usize;
            let mut gb = MeshBuilder::default();
            for gz in 0..grid {
                let za = z0 + (z1 - z0) * (gz as f32 / grid as f32);
                let zb = z0 + (z1 - z0) * ((gz + 1) as f32 / grid as f32);
                for gx in 0..grid {
                    let xa = x0 + (x1 - x0) * (gx as f32 / grid as f32);
                    let xb = x0 + (x1 - x0) * ((gx + 1) as f32 / grid as f32);
                    gb.push_quad(
                        (vec3(xa, -0.06, za), [(xa - x0) / tile, (za - z0) / tile]),
                        (vec3(xa, -0.06, zb), [(xa - x0) / tile, (zb - z0) / tile]),
                        (vec3(xb, -0.06, zb), [(xb - x0) / tile, (zb - z0) / tile]),
                        (vec3(xb, -0.06, za), [(xb - x0) / tile, (za - z0) / tile]),
                        up,
                        pal.ground_tint,
                    );
                }
            }
            gb.build_model(shader, Some(mats.sand))
        } else {
            None
        };

        // 2. Road asphalt + aprons + markings.
        let mut asphalt_b = MeshBuilder::default();
        let mut markings_b = MeshBuilder::default();

        for (pts, closed) in track.paths() {
            if pts.len() < 2 {
                continue;
            }
            let n = pts.len();
            let segs = n - usize::from(!closed);
            let left = offset_path(pts, width * 0.5, 1.0, closed);
            let right = offset_path(pts, width * 0.5, -1.0, closed);
            let apron_l = offset_path(pts, width * 0.57, 1.0, closed);
            let apron_r = offset_path(pts, width * 0.57, -1.0, closed);

            let mut dist = 0.0f32;
            for i in 0..segs {
                let j = (i + 1) % n;
                let next = dist + (pts[j] - pts[i]).len() / (width / 5.0);

                // Apron slightly below asphalt.
                markings_b.push_quad(
                    (to_world(apron_l[i], -1.5), [0.0, 0.0]),
                    (to_world(apron_l[j], -1.5), [0.0, 1.0]),
                    (to_world(apron_r[j], -1.5), [1.0, 1.0]),
                    (to_world(apron_r[i], -1.5), [1.0, 0.0]),
                    up,
                    pal.apron,
                );
                // Main asphalt deck.
                asphalt_b.push_quad(
                    (to_world(left[i], 0.0), [0.0, dist]),
                    (to_world(left[j], 0.0), [0.0, next]),
                    (to_world(right[j], 0.0), [4.0, next]),
                    (to_world(right[i], 0.0), [4.0, dist]),
                    up,
                    [115, 128, 146, 255],
                );
                dist = next;
            }

            // Directional golden chevrons along each road.
            let spacing = width * 1.15;
            let mut carry = spacing * 0.5;
            let thin = width * 0.022;
            for i in 0..segs {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let delta = b - a;
                let len = delta.len();
                if len < 1e-4 {
                    continue;
                }
                let u = delta * (1.0 / len);
                let mut d = carry;
                while d < len {
                    let c = a + u * d;
                    let k = width * 0.16;
                    let tip = c + u * k;
                    for sgn in [-1.0f32, 1.0] {
                        let back = Vec2::new(
                            c.x - u.x * k * 0.6 - u.y * k * 1.1 * sgn,
                            c.y - u.y * k * 0.6 + u.x * k * 1.1 * sgn,
                        );
                        push_ground_strip(&mut markings_b, tip, back, thin, 1.2, [218, 174, 76, 255]);
                    }
                    d += spacing;
                }
                carry = d - len;
            }
        }

        // White lane lines inside the road edges.
        let lanes = road_edges(track, 0.86);
        let lane_w = width * 0.016;
        for &(a, b, _) in &lanes {
            push_ground_strip(&mut markings_b, a, b, lane_w, 1.0, [196, 206, 206, 255]);
        }

        // Start/Finish checkered grid across segment 0.
        if track.points.len() >= 2 {
            let (a, b) = (track.points[0], track.points[1]);
            let u = (b - a).norm();
            let cells = 8;
            for row in 0..2 {
                for col in 0..cells {
                    let t0 = (col as f32 / cells as f32 - 0.5) * width * 0.86;
                    let t1 = ((col + 1) as f32 / cells as f32 - 0.5) * width * 0.86;
                    let f0 = row as f32 * width * 0.07;
                    let f1 = (row + 1) as f32 * width * 0.07;
                    let pt = |t: f32, f: f32| {
                        to_world(
                            Vec2::new(a.x - u.y * t + u.x * f, a.y + u.x * t + u.y * f),
                            1.6,
                        )
                    };
                    let color = if (row + col) % 2 == 0 {
                        [248, 250, 252, 255]
                    } else {
                        [20, 22, 28, 255]
                    };
                    markings_b.push_quad(
                        (pt(t0, f0), [0.0, 0.0]),
                        (pt(t1, f0), [1.0, 0.0]),
                        (pt(t1, f1), [1.0, 1.0]),
                        (pt(t0, f1), [0.0, 1.0]),
                        up,
                        color,
                    );
                }
            }
        }

        // 3. Raised metallic roadside barriers + neon strips (open at fork junctions).
        let edges = road_edges(track, 1.0);
        let mut barrier_b = MeshBuilder::default();
        let mut trim_b = MeshBuilder::default();
        let wall_h = VEHICLE_SCALE * 0.12;
        for &(a, b, amber) in &edges {
            let seg_len = (b - a).len();
            if seg_len < 1.0 {
                continue;
            }
            let dir = (b - a) * (1.0 / seg_len);
            let n_vec = vec3(-dir.y, 0.0, dir.x);
            let u1 = seg_len / VEHICLE_SCALE * 3.0;
            // Double-sided wall faces so both inward and outward edges render cleanly.
            for flip in [false, true] {
                let (p0, p1, nrm) = if flip {
                    (b, a, vec3(-n_vec.x, 0.0, -n_vec.z))
                } else {
                    (a, b, n_vec)
                };
                barrier_b.push_quad(
                    (to_world(p0, 0.0), [0.0, 1.0]),
                    (to_world(p1, 0.0), [u1, 1.0]),
                    (to_world(p1, wall_h), [u1, 0.0]),
                    (to_world(p0, wall_h), [0.0, 0.0]),
                    nrm,
                    [78, 108, 128, 255],
                );
                let neon = if amber {
                    [248, 186, 78, 255]
                } else {
                    [72, 226, 218, 255]
                };
                let offset = Vec2::new(nrm.x, nrm.z) * 1.4;
                trim_b.push_quad(
                    (to_world(p0 + offset, wall_h * 0.62), [0.0, 0.0]),
                    (to_world(p1 + offset, wall_h * 0.62), [1.0, 0.0]),
                    (to_world(p1 + offset, wall_h * 0.80), [1.0, 1.0]),
                    (to_world(p0 + offset, wall_h * 0.80), [0.0, 1.0]),
                    nrm,
                    neon,
                );
                trim_b.push_quad(
                    (to_world(p0 + offset, wall_h * 0.92), [0.0, 0.0]),
                    (to_world(p1 + offset, wall_h * 0.92), [1.0, 0.0]),
                    (to_world(p1 + offset, wall_h * 1.02), [1.0, 1.0]),
                    (to_world(p0 + offset, wall_h * 1.02), [0.0, 1.0]),
                    nrm,
                    [210, 228, 226, 255],
                );
            }
        }

        // 4. Seeded biome scenery split into 4 spatial quadrants so off-camera props are culled!
        let (minx, miny, maxx, maxy) = track.bounds();
        let mid_x = (minx + maxx) * 0.5;
        let mid_y = (miny + maxy) * 0.5;
        let mut stone_q: [MeshBuilder; 4] = Default::default();
        let mut metal_q: [MeshBuilder; 4] = Default::default();
        let mut dynamic_props = Vec::new();
        populate_scenery(track, biome, &pal, mid_x, mid_y, &mut stone_q, &mut metal_q, &mut dynamic_props);

        let q_rad = ((maxx - minx).hypot(maxy - miny) * 0.38 + width * 7.0) * SCALE;
        let qx = (maxx - minx) * 0.25;
        let qy = (maxy - miny) * 0.25;
        let scenery_chunks: Vec<SceneryChunk> = stone_q
            .into_iter()
            .zip(metal_q)
            .enumerate()
            .map(|(qi, (sb, mb))| {
                let cx = mid_x + if qi & 1 != 0 { qx } else { -qx };
                let cy = mid_y + if qi & 2 != 0 { qy } else { -qy };
                SceneryChunk {
                    center: vec3(cx * SCALE, 0.0, cy * SCALE),
                    radius: q_rad,
                    stone: sb.build_model(shader, Some(mats.sandstone)),
                    metal: mb.build_model(shader, Some(mats.titanium)),
                }
            })
            .collect();

        // 5. Batched static Sky Dome gradient + Orbit starfield + Boost pad bases (0 glBufferSubData!).
        let sky_dome = build_sky_dome(biome, &pal, shader);

        let stars_model = if biome == Biome::Orbit {
            let mut sb = MeshBuilder::default();
            let mut s = track.seed ^ 0x05ca_1e55;
            for _ in 0..160 {
                s = hash(s.wrapping_add(0x9e37_79b9_7f4a_7c15));
                let az = ((s >> 40) as f32 / 16_777_216.0) * TAU;
                s = hash(s.wrapping_add(0x517c_c1b7_2722_0a95));
                let el = (((s >> 40) as f32 / 16_777_216.0) - 0.15) * 1.25;
                let r = 240.0;
                let c = vec3(az.cos() * el.cos() * r, el.sin() * r, az.sin() * el.cos() * r);
                let sz = 0.55;
                let t1 = vec3(-az.sin() * sz, 0.0, az.cos() * sz);
                let t2 = vec3(0.0, sz, 0.0);
                let n = vec3(-az.cos(), 0.0, -az.sin());
                let p0 = vec3(c.x - t1.x - t2.x, c.y - t2.y, c.z - t1.z);
                let p1 = vec3(c.x + t1.x - t2.x, c.y - t2.y, c.z + t1.z);
                let p2 = vec3(c.x + t1.x + t2.x, c.y + t2.y, c.z + t1.z);
                let p3 = vec3(c.x - t1.x + t2.x, c.y + t2.y, c.z - t1.z);
                sb.push_quad((p0, [0.0, 0.0]), (p1, [1.0, 0.0]), (p2, [1.0, 1.0]), (p3, [0.0, 1.0]), n, [215, 232, 255, 255]);
            }
            sb.build_model(shader, None)
        } else {
            None
        };

        let mut pad_b = MeshBuilder::default();
        let rad = slipstream_ecs::PAD_RADIUS;
        for center in track.boost_pads() {
            let sides = 16usize;
            for i in 0..sides {
                let a = i as f32 * TAU / sides as f32;
                let b_a = (i + 1) as f32 * TAU / sides as f32;
                let p_in0 = center + Vec2::from_angle(a) * (rad * 0.84);
                let p_in1 = center + Vec2::from_angle(b_a) * (rad * 0.84);
                let p_out0 = center + Vec2::from_angle(a) * rad;
                let p_out1 = center + Vec2::from_angle(b_a) * rad;
                pad_b.push_tri(
                    (to_world(center, 1.6), [0.5, 0.5]),
                    (to_world(p_in1, 1.6), [1.0, 0.0]),
                    (to_world(p_in0, 1.6), [0.0, 0.0]),
                    up,
                    [13, 69, 92, 255],
                );
                pad_b.push_quad(
                    (to_world(p_in0, 2.0), [0.0, 0.0]),
                    (to_world(p_in1, 2.0), [1.0, 0.0]),
                    (to_world(p_out1, 2.0), [1.0, 1.0]),
                    (to_world(p_out0, 2.0), [0.0, 1.0]),
                    up,
                    [85, 238, 255, 255],
                );
            }
        }

        Self {
            seed: track.seed,
            biome,
            sky_dome,
            stars_model,
            ground,
            asphalt: asphalt_b.build_model(shader, Some(mats.asphalt)),
            markings: markings_b.build_model(shader, None),
            barriers: barrier_b.build_model(shader, Some(mats.titanium)),
            barrier_trim: trim_b.build_model(shader, None),
            boost_pads: pad_b.build_model(shader, None),
            scenery_chunks,
            dynamic_props,
        }
    }
}

fn build_sky_dome(biome: Biome, pal: &BiomePalette, shader: Shader) -> Option<Model> {
    let mut b = MeshBuilder::default();
    let sides = 24usize;
    let r = 280.0;
    let top = [pal.sky_top.r, pal.sky_top.g, pal.sky_top.b, 255];
    let hz = [
        (pal.sky_horizon[0] * 255.0) as u8,
        (pal.sky_horizon[1] * 255.0) as u8,
        (pal.sky_horizon[2] * 255.0) as u8,
        255,
    ];
    let mid = [
        ((top[0] as u16 + hz[0] as u16) / 2) as u8,
        ((top[1] as u16 + hz[1] as u16) / 2) as u8,
        ((top[2] as u16 + hz[2] as u16) / 2) as u8,
        255,
    ];
    let bands: [(f32, [u8; 4]); 4] = [
        (-40.0, hz),
        (4.0, hz),
        (42.0, mid),
        (140.0, top),
    ];
    for pair in bands.windows(2) {
        let ((y0, c0), (y1, c1)) = (pair[0], pair[1]);
        for i in 0..sides {
            let a0 = i as f32 * TAU / sides as f32;
            let a1 = (i + 1) as f32 * TAU / sides as f32;
            let n = vec3(-a0.cos(), 0.0, -a0.sin());
            let i0 = b.push_vertex(vec3(a0.cos() * r, y0, a0.sin() * r), n, [0.0, 0.0], c0);
            let i1 = b.push_vertex(vec3(a1.cos() * r, y0, a1.sin() * r), n, [1.0, 0.0], c0);
            let i2 = b.push_vertex(vec3(a1.cos() * r, y1, a1.sin() * r), n, [1.0, 1.0], c1);
            let i3 = b.push_vertex(vec3(a0.cos() * r, y1, a0.sin() * r), n, [0.0, 1.0], c1);
            b.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
        }
    }
    let _ = biome;
    b.build_model(shader, None)
}

fn push_ground_strip(
    b: &mut MeshBuilder,
    p0: Vec2,
    p1: Vec2,
    width: f32,
    lift: f32,
    color: [u8; 4],
) {
    let dir = (p1 - p0).norm();
    let n = Vec2::new(-dir.y, dir.x) * (width * 0.5);
    let up = vec3(0.0, 1.0, 0.0);
    b.push_quad(
        (to_world(p0 + n, lift), [0.0, 0.0]),
        (to_world(p1 + n, lift), [0.0, 1.0]),
        (to_world(p1 - n, lift), [1.0, 1.0]),
        (to_world(p0 - n, lift), [1.0, 0.0]),
        up,
        color,
    );
}

struct Placed {
    pos: Vec2,
    radius: f32,
}

#[allow(clippy::too_many_arguments)]
fn populate_scenery(
    track: &Track,
    biome: Biome,
    pal: &BiomePalette,
    mid_x: f32,
    mid_y: f32,
    stone_q: &mut [MeshBuilder; 4],
    metal_q: &mut [MeshBuilder; 4],
    dynamic_props: &mut Vec<DynamicProp>,
) {
    let quad = |p: Vec2| ((p.x >= mid_x) as usize) | (((p.y >= mid_y) as usize) << 1);
    let width = track.width;
    let mut rng_state = track.seed ^ 0x51ab_1e55;
    let mut next_f = || {
        rng_state = hash(rng_state.wrapping_add(0x9e37_79b9_7f4a_7c15));
        (rng_state >> 40) as f32 / 16_777_216.0
    };
    let mut placed: Vec<Placed> = Vec::new();

    let mut try_place = |pos: Vec2, radius: f32| -> bool {
        if track.nearest(pos).1 < width * 0.88 + radius {
            return false;
        }
        if placed.iter().any(|q| (q.pos - pos).len() < (q.radius + radius) * 0.92) {
            return false;
        }
        placed.push(Placed { pos, radius });
        true
    };

    for (pts, closed) in track.paths() {
        let segs = pts.len().saturating_sub(usize::from(!closed));
        for i in (0..segs).step_by(3) {
            let dir = (pts[(i + 1) % pts.len()] - pts[i]).norm();
            let normal = Vec2::new(-dir.y, dir.x);
            for side in [-1.0f32, 1.0] {
                if next_f() < 0.25 {
                    continue;
                }
                let kind_roll = (next_f() * 3.0) as u8;
                let radius = width * (0.45 + next_f() * 0.55);
                let position = pts[i]
                    + normal * (side * (width * (1.15 + next_f() * 1.8) + radius))
                    + dir * (width * (next_f() - 0.5));
                if !try_place(position, radius) {
                    continue;
                }
                let qi = quad(position);
                let angle = dir.y.atan2(dir.x) + TAU * 0.25;
                let prop_seed = hash(track.seed ^ (i as u64) ^ side.to_bits() as u64);

                match (biome, kind_roll) {
                    (Biome::Ocean, 1) => {
                        let h = width * (1.8 + next_f() * 0.7);
                        push_ring_mesh(
                            &mut metal_q[qi],
                            position,
                            radius,
                            h,
                            angle,
                            prop_seed,
                            &[(0.0, 0.14), (0.82, 0.055), (0.87, 0.15)],
                            6,
                            false,
                            [172, 192, 196, 255],
                            [208, 224, 224, 255],
                        );
                        dynamic_props.push(DynamicProp {
                            position,
                            radius,
                            height: h,
                            angle,
                            kind: DynamicPropKind::Turbine,
                        });
                    }
                    (Biome::Ocean, 2) => {
                        let h = width * (0.9 + next_f() * 0.7);
                        push_ring_mesh(
                            &mut metal_q[qi],
                            position,
                            radius,
                            h,
                            angle,
                            prop_seed,
                            &[
                                (0.0, 0.65),
                                (0.13, 0.74),
                                (0.20, 0.36),
                                (0.65, 0.36),
                                (0.72, 0.70),
                                (0.78, 0.65),
                            ],
                            7,
                            false,
                            [154, 174, 178, 255],
                            [194, 217, 215, 255],
                        );
                        dynamic_props.push(DynamicProp {
                            position,
                            radius,
                            height: h,
                            angle,
                            kind: DynamicPropKind::Relay,
                        });
                    }
                    (Biome::Desert, 1) => {
                        let h = width * (1.0 + next_f() * 0.8);
                        push_ring_mesh(
                            &mut stone_q[qi],
                            position,
                            radius,
                            h,
                            angle,
                            prop_seed,
                            &[
                                (0.0, 0.80),
                                (0.18, 0.48),
                                (0.70, 0.28),
                                (0.78, 1.0),
                                (0.94, 0.91),
                                (1.0, 0.65),
                            ],
                            7,
                            true,
                            pal.rock,
                            pal.rock_cap,
                        );
                    }
                    (Biome::Desert, 2) | (Biome::Orbit, 2) => {
                        let h = width * if biome == Biome::Desert { 0.42 } else { 1.6 };
                        push_ring_mesh(
                            &mut metal_q[qi],
                            position,
                            radius,
                            h,
                            angle,
                            prop_seed,
                            &[(0.0, 0.12), (0.60, 0.10), (0.76, 0.22)],
                            6,
                            false,
                            [112, 140, 162, 255],
                            [184, 210, 224, 255],
                        );
                        push_solar_wings(&mut metal_q[qi], position, radius, h, angle);
                        dynamic_props.push(DynamicProp {
                            position,
                            radius,
                            height: h,
                            angle,
                            kind: DynamicPropKind::Array,
                        });
                    }
                    (Biome::Orbit, 1) => {
                        let h = width * (1.8 + next_f() * 0.6);
                        push_habitat_ring(&mut metal_q[qi], position, radius, h, angle);
                        dynamic_props.push(DynamicProp {
                            position,
                            radius,
                            height: h,
                            angle,
                            kind: DynamicPropKind::Habitat,
                        });
                    }
                    _ => {
                        let h = width * (0.85 + next_f() * 0.9);
                        let profile: &[(f32, f32)] = match biome {
                            Biome::Ocean => &[(0.0, 1.0), (0.12, 0.96), (0.65, 0.67), (1.0, 0.35)],
                            Biome::Desert => &[
                                (0.0, 1.0),
                                (0.18, 0.95),
                                (0.50, 0.72),
                                (0.64, 0.87),
                                (1.0, 0.66),
                            ],
                            Biome::Orbit => &[
                                (0.18, 0.12),
                                (0.32, 0.72),
                                (0.58, 1.0),
                                (0.82, 0.70),
                                (1.0, 0.15),
                            ],
                        };
                        push_ring_mesh(
                            &mut stone_q[qi],
                            position,
                            radius,
                            h,
                            angle,
                            prop_seed,
                            profile,
                            7,
                            true,
                            pal.rock,
                            pal.rock_cap,
                        );
                    }
                }
            }
        }
    }

    // Large distant landmark formations along the horizon.
    for i in (0..track.points.len()).step_by(8) {
        let dir = (track.points[(i + 1) % track.points.len()] - track.points[i]).norm();
        let normal = Vec2::new(-dir.y, dir.x);
        let side = if i % 16 == 0 { -1.0 } else { 1.0 };
        let position = track.points[i] + normal * (side * width * (5.5 + next_f() * 3.0));
        let radius = width * (1.6 + next_f() * 1.2);
        let height = width * (1.8 + next_f() * 1.4);
        if !try_place(position, radius) {
            continue;
        }
        let qi = quad(position);
        let profile: &[(f32, f32)] = match biome {
            Biome::Ocean => &[(0.0, 1.0), (0.20, 0.90), (0.72, 0.60), (1.0, 0.28)],
            Biome::Desert => &[(0.0, 1.0), (0.25, 0.92), (0.60, 0.72), (1.0, 0.64)],
            Biome::Orbit => &[(0.18, 0.15), (0.40, 0.88), (0.65, 0.95), (1.0, 0.18)],
        };
        push_ring_mesh(
            &mut stone_q[qi],
            position,
            radius,
            height,
            next_f() * TAU,
            hash(track.seed ^ (i as u64) ^ 0xfa2),
            profile,
            7,
            true,
            pal.rock,
            pal.rock_cap,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_ring_mesh(
    b: &mut MeshBuilder,
    pos: Vec2,
    radius: f32,
    height: f32,
    base_angle: f32,
    seed: u64,
    profile: &[(f32, f32)],
    sides: usize,
    jittered: bool,
    side_color: [u8; 4],
    cap_color: [u8; 4],
) {
    let ring_pt = |i: usize, r_frac: f32| {
        let a = i as f32 * TAU / sides as f32 + base_angle;
        let jitter = if jittered {
            0.82 + (hash(seed ^ i as u64) % 100) as f32 * 0.0018
        } else {
            1.0
        };
        pos + Vec2::from_angle(a) * (radius * r_frac * jitter)
    };
    for pair in profile.windows(2) {
        let ((h0, r0), (h1, r1)) = (pair[0], pair[1]);
        for i in 0..sides {
            let j = (i + 1) % sides;
            let p0 = to_world(ring_pt(i, r0), h0 * height);
            let p1 = to_world(ring_pt(j, r0), h0 * height);
            let p2 = to_world(ring_pt(j, r1), h1 * height);
            let p3 = to_world(ring_pt(i, r1), h1 * height);
            let mid_a = (i as f32 + 0.5) * TAU / sides as f32 + base_angle;
            let nrm = vec3(mid_a.cos(), 0.25, mid_a.sin());
            let (u0, u1) = (i as f32 / sides as f32 * 3.0, (i + 1) as f32 / sides as f32 * 3.0);
            let (v0, v1) = (h0 * height / radius.max(1.0), h1 * height / radius.max(1.0));
            b.push_quad((p0, [u0, v0]), (p3, [u0, v1]), (p2, [u1, v1]), (p1, [u1, v0]), nrm, side_color);
        }
    }
    if let Some(&(h_top, r_top)) = profile.last()
        && r_top > 0.05
    {
        let center = to_world(pos, h_top * height);
        let up = vec3(0.0, 1.0, 0.0);
        for i in 0..sides {
            let j = (i + 1) % sides;
            let p0 = to_world(ring_pt(i, r_top), h_top * height);
            let p1 = to_world(ring_pt(j, r_top), h_top * height);
            b.push_tri((center, [0.5, 0.5]), (p1, [1.0, 0.0]), (p0, [0.0, 0.0]), up, cap_color);
        }
    }
}

fn push_solar_wings(b: &mut MeshBuilder, pos: Vec2, radius: f32, height: f32, angle: f32) {
    let axis = Vec2::from_angle(angle);
    let normal = Vec2::new(-axis.y, axis.x);
    let up = vec3(0.0, 0.85, 0.52);
    for side in [-1.0f32, 1.0] {
        let p0 = to_world(pos + axis * (side * radius * 0.22) - normal * (radius * 0.26), height * 0.56);
        let p1 = to_world(pos + axis * (side * radius * 0.92) - normal * (radius * 0.26), height * 0.56);
        let p2 = to_world(pos + axis * (side * radius * 0.92) + normal * (radius * 0.26), height * 0.70);
        let p3 = to_world(pos + axis * (side * radius * 0.22) + normal * (radius * 0.26), height * 0.70);
        b.push_quad((p0, [0.0, 0.0]), (p1, [2.0, 0.0]), (p2, [2.0, 1.0]), (p3, [0.0, 1.0]), up, [44, 102, 168, 255]);
        b.push_quad((p0, [0.0, 0.0]), (p3, [0.0, 1.0]), (p2, [2.0, 1.0]), (p1, [2.0, 0.0]), vec3(0.0, -0.85, -0.52), [32, 68, 118, 255]);
    }
}

fn push_habitat_ring(b: &mut MeshBuilder, pos: Vec2, radius: f32, height: f32, angle: f32) {
    let axis = Vec2::from_angle(angle);
    let normal = Vec2::new(-axis.y, axis.x);
    let center_h = height * 0.58;
    let sides = 20;
    let r_out = radius;
    let r_in = radius * 0.76;
    let half_t = radius * 0.11;
    let pt = |a: f32, r: f32, side: f32| {
        to_world(
            pos + axis * (a.cos() * r) + normal * (side * half_t),
            center_h + a.sin() * r,
        )
    };
    for i in 0..sides {
        let a = i as f32 * TAU / sides as f32;
        let c = (i + 1) as f32 * TAU / sides as f32;
        let col = if i % 4 == 0 {
            [112, 226, 242, 255]
        } else {
            [92, 120, 152, 255]
        };
        let n_front = vec3(normal.x, 0.0, normal.y);
        let n_back = vec3(-normal.x, 0.0, -normal.y);
        b.push_quad((pt(a, r_out, 1.0), [0.0, 0.0]), (pt(c, r_out, 1.0), [1.0, 0.0]), (pt(c, r_in, 1.0), [1.0, 1.0]), (pt(a, r_in, 1.0), [0.0, 1.0]), n_front, col);
        b.push_quad((pt(a, r_in, -1.0), [0.0, 1.0]), (pt(c, r_in, -1.0), [1.0, 1.0]), (pt(c, r_out, -1.0), [1.0, 0.0]), (pt(a, r_out, -1.0), [0.0, 0.0]), n_back, col);
        let mid = (a + c) * 0.5;
        let n_out = vec3(axis.x * mid.cos(), mid.sin(), axis.y * mid.cos());
        b.push_quad((pt(a, r_out, -1.0), [0.0, 0.0]), (pt(c, r_out, -1.0), [1.0, 0.0]), (pt(c, r_out, 1.0), [1.0, 1.0]), (pt(a, r_out, 1.0), [0.0, 1.0]), n_out, [74, 96, 124, 255]);
    }
}
