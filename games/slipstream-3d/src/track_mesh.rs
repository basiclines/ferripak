//! Builds the elevated 3D Wipeout mag-lev viaduct circuit, translucent energy fences,
//! corner chevron pylons, start gantry placement and biome hero landmark instances.

use std::f32::consts::TAU;

use raylib::*;
use slipstream_ecs::{
    Biome, VEHICLE_SCALE, hash, offset_path, road_edges,
    track::{Track, Vec2, circumradius},
};

use crate::qoi;

pub const SCALE: f32 = 0.01;
/// The track deck hovers above the ocean/desert floor like a Wipeout mag-lev viaduct.
pub const DECK_ELEVATION: f32 = 1.65;

pub fn to_world(p: Vec2, height_world: f32) -> Vector3 {
    vec3(p.x * SCALE, DECK_ELEVATION + height_world * SCALE, p.y * SCALE)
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
    pub ocean: Texture,
    pub shadow_tex: Texture,
    pub ag_glow_tex: Texture,
}

impl Materials {
    pub fn load() -> Self {
        const RAW: &[u8] = include_bytes!("../assets/materials.bin");
        let blobs = qoi::parse_qpak(RAW);
        assert_eq!(blobs.len(), 6, "expected 6 world/VFX QOI textures");

        let load_tiled_rgb = |idx: usize| {
            let (w, h, ch, px) = qoi::decode_qoi(blobs[idx]);
            assert_eq!(ch, 3);
            let (chain, levels) = qoi::build_mipmaps(w, h, 3, &px);
            let tex = load_texture_rgb(w as i32, h as i32, &chain, levels);
            SetTextureFilter(tex, TEXTURE_FILTER_BILINEAR);
            SetTextureWrap(tex, TEXTURE_WRAP_REPEAT);
            tex
        };

        // Unpack 128x128 RGBA shadow/glow channels into dedicated soft shadow & AG-glow textures.
        let (sw, sh, sch, spx) = qoi::decode_qoi(blobs[5]);
        assert_eq!(sch, 4);
        let mut sh_rgba = vec![0u8; sw * sh * 4];
        let mut ag_rgba = vec![0u8; sw * sh * 4];
        for i in 0..(sw * sh) {
            let shadow = spx[i * 4];
            let ring = spx[i * 4 + 1];
            sh_rgba[i * 4] = 4;
            sh_rgba[i * 4 + 1] = 8;
            sh_rgba[i * 4 + 2] = 14;
            sh_rgba[i * 4 + 3] = ((shadow as u32 * 185) / 255) as u8;

            ag_rgba[i * 4] = 74;
            ag_rgba[i * 4 + 1] = 228;
            ag_rgba[i * 4 + 2] = 255;
            ag_rgba[i * 4 + 3] = ((ring as u32 * 135) / 255) as u8;
        }
        let shadow_tex = load_texture_rgba(sw as i32, sh as i32, &sh_rgba, 1);
        SetTextureFilter(shadow_tex, TEXTURE_FILTER_BILINEAR);
        SetTextureWrap(shadow_tex, TEXTURE_WRAP_CLAMP);

        let ag_glow_tex = load_texture_rgba(sw as i32, sh as i32, &ag_rgba, 1);
        SetTextureFilter(ag_glow_tex, TEXTURE_FILTER_BILINEAR);
        SetTextureWrap(ag_glow_tex, TEXTURE_WRAP_CLAMP);

        Self {
            asphalt: load_tiled_rgb(0),
            sandstone: load_tiled_rgb(1),
            sand: load_tiled_rgb(2),
            titanium: load_tiled_rgb(3),
            ocean: load_tiled_rgb(4),
            shadow_tex,
            ag_glow_tex,
        }
    }
}

pub struct BiomeLook {
    pub sky_top: Color,
    pub sky_horizon: [f32; 3],
    pub sun_dir: [f32; 3],
    pub sky_lit_top: [f32; 3],
    pub sky_lit_bot: [f32; 3],
    pub rim_color: [f32; 3],
    pub ground_tint: [u8; 4],
    pub viaduct_tint: [u8; 4],
    pub planet_color: Color,
    pub planet_pos: Vector3,
    pub planet_radius: f32,
    pub fog_range: [f32; 2],
}

pub fn biome_look(biome: Biome) -> BiomeLook {
    match biome {
        Biome::Ocean => BiomeLook {
            sky_top: Color { r: 20, g: 58, b: 102, a: 255 },
            sky_horizon: [146.0 / 255.0, 188.0 / 255.0, 206.0 / 255.0],
            sun_dir: [-0.36, 0.80, 0.48],
            sky_lit_top: [0.64, 0.80, 0.96],
            sky_lit_bot: [0.12, 0.26, 0.36],
            rim_color: [0.38, 0.86, 1.00],
            ground_tint: [198, 226, 240, 255],
            viaduct_tint: [52, 78, 96, 255],
            planet_color: Color { r: 196, g: 218, b: 230, a: 255 },
            planet_pos: vec3(150.0, 74.0, -185.0),
            planet_radius: 17.0,
            fog_range: [38.0, 170.0],
        },
        Biome::Desert => BiomeLook {
            sky_top: Color { r: 72, g: 98, b: 132, a: 255 },
            sky_horizon: [224.0 / 255.0, 184.0 / 255.0, 146.0 / 255.0],
            sun_dir: [-0.42, 0.78, 0.46],
            sky_lit_top: [0.95, 0.84, 0.70],
            sky_lit_bot: [0.44, 0.28, 0.18],
            rim_color: [1.00, 0.78, 0.48],
            ground_tint: [216, 174, 126, 255],
            viaduct_tint: [96, 76, 66, 255],
            planet_color: Color { r: 236, g: 176, b: 138, a: 255 },
            planet_pos: vec3(-155.0, 78.0, -170.0),
            planet_radius: 28.0,
            fog_range: [30.0, 150.0],
        },
        Biome::Orbit => BiomeLook {
            sky_top: Color { r: 4, g: 7, b: 20, a: 255 },
            sky_horizon: [14.0 / 255.0, 22.0 / 255.0, 44.0 / 255.0],
            sun_dir: [-0.30, 0.72, 0.62],
            sky_lit_top: [0.46, 0.62, 0.92],
            sky_lit_bot: [0.10, 0.14, 0.26],
            rim_color: [0.46, 0.90, 1.00],
            ground_tint: [0, 0, 0, 0],
            viaduct_tint: [44, 58, 82, 255],
            planet_color: Color { r: 38, g: 118, b: 178, a: 255 },
            planet_pos: vec3(115.0, -48.0, -165.0),
            planet_radius: 86.0,
            fog_range: [36.0, 180.0],
        },
    }
}

#[derive(Clone, Copy)]
pub enum LandmarkKind {
    Turbine,
    SeaRelay,
    SeaStack,
    DesertMesa,
    DesertSpire,
    SolarArray,
    Habitat,
    Asteroid,
}

#[derive(Clone, Copy)]
pub struct Landmark {
    pub pos: Vector3,
    pub yaw_deg: f32,
    pub scale: Vector3,
    pub kind: LandmarkKind,
    pub phase: f32,
}

#[derive(Clone, Copy)]
pub struct ChevronSign {
    pub pos: Vector3,
    pub yaw_deg: f32,
}

pub struct TrackChunk {
    pub center: Vector3,
    pub radius: f32,
    pub asphalt: Option<Model>,
    pub viaduct: Option<Model>,
    pub markings: Option<Model>,
    pub barriers: Option<Model>,
    pub barrier_neon: Option<Model>,
    pub energy_fence: Option<Model>,
}

pub struct Circuit3D {
    pub seed: u64,
    pub biome: Biome,
    pub sky_dome: Option<Model>,
    pub stars_model: Option<Model>,
    pub ground: Option<Model>,
    pub chunks: Vec<TrackChunk>,
    pub boost_pads: Option<Model>,
    pub gantry_pos: Vector3,
    pub gantry_yaw: f32,
    pub gantry_scale: f32,
    pub chevrons: Vec<ChevronSign>,
    pub landmarks: Vec<Landmark>,
}

impl Circuit3D {
    pub fn unload(self) {
        for model in [self.sky_dome, self.stars_model, self.ground, self.boost_pads]
            .into_iter()
            .flatten()
        {
            UnloadModel(model);
        }
        for c in self.chunks {
            for model in [
                c.asphalt,
                c.viaduct,
                c.markings,
                c.barriers,
                c.barrier_neon,
                c.energy_fence,
            ]
            .into_iter()
            .flatten()
            {
                UnloadModel(model);
            }
        }
    }

    pub fn build(track: &Track, shader: Shader, mats: &Materials) -> Self {
        let biome = track.biome();
        let look = biome_look(biome);
        let width = track.width;
        let up = vec3(0.0, 1.0, 0.0);

        // 1. Subdivided ground grid below the elevated viaduct so vertex fog is accurate everywhere.
        let ground = if biome != Biome::Orbit {
            let (minx, miny, maxx, maxy) = track.bounds();
            let pad = 26_000.0;
            let x0 = (minx - pad) * SCALE;
            let x1 = (maxx + pad) * SCALE;
            let z0 = (miny - pad) * SCALE;
            let z1 = (maxy + pad) * SCALE;
            let tile = if biome == Biome::Ocean { 16.0 } else { 12.0 };
            let grid = 16usize;
            let mut gb = MeshBuilder::default();
            for gz in 0..grid {
                let za = z0 + (z1 - z0) * (gz as f32 / grid as f32);
                let zb = z0 + (z1 - z0) * ((gz + 1) as f32 / grid as f32);
                for gx in 0..grid {
                    let xa = x0 + (x1 - x0) * (gx as f32 / grid as f32);
                    let xb = x0 + (x1 - x0) * ((gx + 1) as f32 / grid as f32);
                    gb.push_quad(
                        (vec3(xa, 0.0, za), [(xa - x0) / tile, (za - z0) / tile]),
                        (vec3(xa, 0.0, zb), [(xa - x0) / tile, (zb - z0) / tile]),
                        (vec3(xb, 0.0, zb), [(xb - x0) / tile, (zb - z0) / tile]),
                        (vec3(xb, 0.0, za), [(xb - x0) / tile, (za - z0) / tile]),
                        up,
                        look.ground_tint,
                    );
                }
            }
            let ground_tex = if biome == Biome::Ocean { mats.ocean } else { mats.sand };
            gb.build_model(shader, Some(ground_tex))
        } else {
            None
        };

        // 2. Elevated 3D mag-lev viaduct split across 4 spatial quadrants for frustum culling!
        let (minx, miny, maxx, maxy) = track.bounds();
        let mid_x = (minx + maxx) * 0.5;
        let mid_y = (miny + maxy) * 0.5;
        let quad = |p: Vec2| ((p.x >= mid_x) as usize) | (((p.y >= mid_y) as usize) << 1);

        let mut asphalt_q: [MeshBuilder; 4] = Default::default();
        let mut viaduct_q: [MeshBuilder; 4] = Default::default();
        let mut markings_q: [MeshBuilder; 4] = Default::default();

        let girder_depth = -95.0; // 0.95 units thick structural deck below road surface
        for (pts, closed) in track.paths() {
            if pts.len() < 2 {
                continue;
            }
            let n = pts.len();
            let segs = n - usize::from(!closed);
            let left = offset_path(pts, width * 0.5, 1.0, closed);
            let right = offset_path(pts, width * 0.5, -1.0, closed);
            let curb_l = offset_path(pts, width * 0.57, 1.0, closed);
            let curb_r = offset_path(pts, width * 0.57, -1.0, closed);
            let under_l = offset_path(pts, width * 0.44, 1.0, closed);
            let under_r = offset_path(pts, width * 0.44, -1.0, closed);

            let mut dist = 0.0f32;
            for i in 0..segs {
                let j = (i + 1) % n;
                let seg_len = (pts[j] - pts[i]).len();
                let next = dist + seg_len / (width / 5.0);
                let qi = quad((pts[i] + pts[j]) * 0.5);

                // Textured asphalt deck
                asphalt_q[qi].push_quad(
                    (to_world(left[i], 0.0), [0.0, dist]),
                    (to_world(left[j], 0.0), [0.0, next]),
                    (to_world(right[j], 0.0), [4.0, next]),
                    (to_world(right[i], 0.0), [4.0, dist]),
                    up,
                    [110, 124, 146, 255],
                );

                // Outer metallic curb shoulder
                viaduct_q[qi].push_quad(
                    (to_world(curb_l[i], -2.0), [0.0, dist]),
                    (to_world(curb_l[j], -2.0), [0.0, next]),
                    (to_world(curb_r[j], -2.0), [2.0, next]),
                    (to_world(curb_r[i], -2.0), [2.0, dist]),
                    up,
                    look.viaduct_tint,
                );

                // Angled structural viaduct skirts descending from the outer deck edge
                let dir = (pts[j] - pts[i]).norm();
                let n_left = vec3(-dir.y * 0.9, -0.42, dir.x * 0.9);
                let n_right = vec3(dir.y * 0.9, -0.42, -dir.x * 0.9);
                viaduct_q[qi].push_quad(
                    (to_world(curb_l[i], -2.0), [0.0, 0.0]),
                    (to_world(under_l[i], girder_depth), [0.0, 1.0]),
                    (to_world(under_l[j], girder_depth), [2.0, 1.0]),
                    (to_world(curb_l[j], -2.0), [2.0, 0.0]),
                    n_left,
                    look.viaduct_tint,
                );
                viaduct_q[qi].push_quad(
                    (to_world(curb_r[j], -2.0), [2.0, 0.0]),
                    (to_world(under_r[j], girder_depth), [2.0, 1.0]),
                    (to_world(under_r[i], girder_depth), [0.0, 1.0]),
                    (to_world(curb_r[i], -2.0), [0.0, 0.0]),
                    n_right,
                    look.viaduct_tint,
                );

                // Concrete/steel viaduct support piers down into water/canyon every 8th segment
                if biome != Biome::Orbit && i % 8 == 0 {
                    let c = pts[i];
                    let pw = width * 0.16;
                    let pl = width * 0.08;
                    let lat = Vec2::new(-dir.y, dir.x);
                    let corners = [
                        c + lat * pw + dir * pl,
                        c - lat * pw + dir * pl,
                        c - lat * pw - dir * pl,
                        c + lat * pw - dir * pl,
                    ];
                    let top_y = DECK_ELEVATION + girder_depth * SCALE;
                    for e in 0..4 {
                        let a = corners[e];
                        let b = corners[(e + 1) % 4];
                        let ed = (b - a).norm();
                        let en = vec3(ed.y, 0.0, -ed.x);
                        viaduct_q[qi].push_quad(
                            (vec3(a.x * SCALE, 0.0, a.y * SCALE), [0.0, 1.0]),
                            (vec3(b.x * SCALE, 0.0, b.y * SCALE), [1.0, 1.0]),
                            (vec3(b.x * SCALE, top_y, b.y * SCALE), [1.0, 0.0]),
                            (vec3(a.x * SCALE, top_y, a.y * SCALE), [0.0, 0.0]),
                            en,
                            look.viaduct_tint,
                        );
                    }
                }
                dist = next;
            }

            // Glowing directional chevrons embedded in the asphalt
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
                    let qi = quad(c);
                    let k = width * 0.16;
                    let tip = c + u * k;
                    for sgn in [-1.0f32, 1.0] {
                        let back = Vec2::new(
                            c.x - u.x * k * 0.6 - u.y * k * 1.1 * sgn,
                            c.y - u.y * k * 0.6 + u.x * k * 1.1 * sgn,
                        );
                        push_ground_strip(&mut markings_q[qi], tip, back, thin, 1.4, [242, 198, 92, 255]);
                    }
                    d += spacing;
                }
                carry = d - len;
            }
        }

        // Crisp glowing lane edge stripes + sleek central mag-lev guide rail
        let lanes = road_edges(track, 0.87);
        let lane_w = width * 0.015;
        for &(a, b, _) in &lanes {
            let qi = quad((a + b) * 0.5);
            push_ground_strip(&mut markings_q[qi], a, b, lane_w, 1.1, [196, 224, 232, 255]);
        }
        let mag_w = width * 0.012;
        for (pts, closed) in track.paths() {
            let n = pts.len();
            let segs = n.saturating_sub(usize::from(!closed));
            for i in 0..segs {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let qi = quad((a + b) * 0.5);
                push_ground_strip(&mut markings_q[qi], a, b, mag_w, 0.9, [52, 168, 198, 185]);
            }
        }

        // Start/Finish checkered grid
        let (mut gantry_pos, mut gantry_yaw) = (Vector3::default(), 0.0f32);
        if track.points.len() >= 2 {
            let (a, b) = (track.points[0], track.points[1]);
            let qi = quad(a);
            let u = (b - a).norm();
            gantry_pos = to_world(a, 0.0);
            gantry_yaw = -u.y.atan2(u.x).to_degrees();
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
                            1.8,
                        )
                    };
                    let color = if (row + col) % 2 == 0 {
                        [250, 252, 255, 255]
                    } else {
                        [18, 22, 30, 255]
                    };
                    markings_q[qi].push_quad(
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

        // 3. Sculpted titanium barriers + bright neon rails + translucent holographic energy fence.
        let edges = road_edges(track, 1.0);
        let mut barrier_q: [MeshBuilder; 4] = Default::default();
        let mut neon_q: [MeshBuilder; 4] = Default::default();
        let mut fence_q: [MeshBuilder; 4] = Default::default();
        let wall_h = VEHICLE_SCALE * 0.13;
        let fence_top = VEHICLE_SCALE * 0.25;
        for (ei, &(a, b, amber)) in edges.iter().enumerate() {
            let seg_len = (b - a).len();
            if seg_len < 1.0 {
                continue;
            }
            let qi = quad((a + b) * 0.5);
            let dir = (b - a) * (1.0 / seg_len);
            let n_vec = vec3(-dir.y, 0.0, dir.x);
            let u1 = seg_len / VEHICLE_SCALE * 3.0;
            for flip in [false, true] {
                let (p0, p1, nrm) = if flip {
                    (b, a, vec3(-n_vec.x, 0.0, -n_vec.z))
                } else {
                    (a, b, n_vec)
                };
                barrier_q[qi].push_quad(
                    (to_world(p0, 0.0), [0.0, 1.0]),
                    (to_world(p1, 0.0), [u1, 1.0]),
                    (to_world(p1, wall_h), [u1, 0.0]),
                    (to_world(p0, wall_h), [0.0, 0.0]),
                    nrm,
                    [92, 114, 136, 255],
                );
                let neon = if amber {
                    [255, 186, 68, 255]
                } else {
                    [68, 242, 238, 255]
                };
                let off = Vec2::new(nrm.x, nrm.z) * 1.5;
                neon_q[qi].push_quad(
                    (to_world(p0 + off, wall_h * 0.62), [0.0, 0.0]),
                    (to_world(p1 + off, wall_h * 0.62), [1.0, 0.0]),
                    (to_world(p1 + off, wall_h * 0.84), [1.0, 1.0]),
                    (to_world(p0 + off, wall_h * 0.84), [0.0, 1.0]),
                    nrm,
                    neon,
                );
                let fence_col = if amber {
                    [255, 180, 68, 52]
                } else {
                    [68, 238, 255, 48]
                };
                fence_q[qi].push_quad(
                    (to_world(p0, wall_h * 1.02), [0.0, 0.0]),
                    (to_world(p1, wall_h * 1.02), [1.0, 0.0]),
                    (to_world(p1, fence_top), [1.0, 1.0]),
                    (to_world(p0, fence_top), [0.0, 1.0]),
                    nrm,
                    fence_col,
                );
            }
            // Sculpted metallic barrier top coping rail + periodic vertical stanchion posts
            let cap_in = Vec2::new(-dir.y, dir.x) * (VEHICLE_SCALE * 0.018);
            barrier_q[qi].push_quad(
                (to_world(a - cap_in, wall_h), [0.0, 0.0]),
                (to_world(b - cap_in, wall_h), [u1, 0.0]),
                (to_world(b + cap_in, wall_h), [u1, 0.25]),
                (to_world(a + cap_in, wall_h), [0.0, 0.25]),
                up,
                [148, 170, 192, 255],
            );
            if ei % 3 == 0 {
                let p_mid = (a + b) * 0.5;
                let pw = dir * (VEHICLE_SCALE * 0.022);
                let pn = Vec2::new(-dir.y, dir.x) * (VEHICLE_SCALE * 0.028);
                let post_h = fence_top * 1.04;
                for sgn in [-1.0f32, 1.0] {
                    let q0 = p_mid - pw + pn * sgn;
                    let q1 = p_mid + pw + pn * sgn;
                    let nr = vec3(n_vec.x * sgn, 0.0, n_vec.z * sgn);
                    barrier_q[qi].push_quad(
                        (to_world(q0, 0.0), [0.0, 1.0]),
                        (to_world(q1, 0.0), [0.4, 1.0]),
                        (to_world(q1, post_h), [0.4, 0.0]),
                        (to_world(q0, post_h), [0.0, 0.0]),
                        nr,
                        [118, 138, 158, 255],
                    );
                }
            }
        }

        let viaduct_tex = if biome == Biome::Desert { mats.sandstone } else { mats.titanium };
        let q_rad = ((maxx - minx).hypot(maxy - miny) * 0.36 + width * 2.5) * SCALE;
        let qx = (maxx - minx) * 0.25;
        let qy = (maxy - miny) * 0.25;
        let mut chunks = Vec::with_capacity(4);
        let [a0, a1, a2, a3] = asphalt_q;
        let [v0, v1, v2, v3] = viaduct_q;
        let [m0, m1, m2, m3] = markings_q;
        let [b0, b1, b2, b3] = barrier_q;
        let [n0, n1, n2, n3] = neon_q;
        let [f0, f1, f2, f3] = fence_q;
        for (qi, (ab, vb, mb, bb, nb, fb)) in [
            (a0, v0, m0, b0, n0, f0),
            (a1, v1, m1, b1, n1, f1),
            (a2, v2, m2, b2, n2, f2),
            (a3, v3, m3, b3, n3, f3),
        ]
        .into_iter()
        .enumerate()
        {
            let cx = mid_x + if qi & 1 != 0 { qx } else { -qx };
            let cy = mid_y + if qi & 2 != 0 { qy } else { -qy };
            chunks.push(TrackChunk {
                center: vec3(cx * SCALE, DECK_ELEVATION, cy * SCALE),
                radius: q_rad,
                asphalt: ab.build_model(shader, Some(mats.asphalt)),
                viaduct: vb.build_model(shader, Some(viaduct_tex)),
                markings: mb.build_model(shader, None),
                barriers: bb.build_model(shader, Some(mats.titanium)),
                barrier_neon: nb.build_model(shader, None),
                energy_fence: fb.build_model(shader, None),
            });
        }

        // 4. Corner-warning Chevron Pylons on outside of tight corners!
        let mut chevrons = Vec::new();
        let n = track.points.len();
        for i in (0..n).step_by(3) {
            let a = track.points[(i + n - 1) % n];
            let b = track.points[i];
            let c = track.points[(i + 1) % n];
            if circumradius(a, b, c) < width * 3.8 {
                let d0 = (b - a).norm();
                let d1 = (c - b).norm();
                // Cross > 0 means turning clockwise (right); outside of turn is left (-normal).
                let side = if d0.cross(d1) > 0.0 { -1.0 } else { 1.0 };
                let normal = Vec2::new(-d0.y, d0.x);
                let pos_2d = b + normal * (side * width * 0.64);
                if track.nearest(pos_2d).1 >= width * 0.54 {
                    chevrons.push(ChevronSign {
                        pos: to_world(pos_2d, 0.0),
                        yaw_deg: -d0.y.atan2(d0.x).to_degrees(),
                    });
                }
            }
        }

        // 5. Seeded Blender 3D biome landmarks.
        let landmarks = populate_landmarks(track, biome);

        // 6. Batched static Sky Dome, Orbit Starfield & Boost Pad bases (0 glBufferSubData!).
        let sky_dome = build_sky_dome(&look, shader);
        let stars_model = if biome == Biome::Orbit {
            let mut sb = MeshBuilder::default();
            let mut s = track.seed ^ 0x05ca_1e55;
            for _ in 0..180 {
                s = hash(s.wrapping_add(0x9e37_79b9_7f4a_7c15));
                let az = ((s >> 40) as f32 / 16_777_216.0) * TAU;
                s = hash(s.wrapping_add(0x517c_c1b7_2722_0a95));
                let el = (((s >> 40) as f32 / 16_777_216.0) - 0.18) * 1.3;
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
                let c_idx = pad_b.push_vertex(to_world(center, 1.8), up, [0.5, 0.5], [10, 52, 78, 255]);
                let i0 = pad_b.push_vertex(to_world(p_in1, 1.8), up, [1.0, 0.0], [10, 52, 78, 255]);
                let i1 = pad_b.push_vertex(to_world(p_in0, 1.8), up, [0.0, 0.0], [10, 52, 78, 255]);
                pad_b.indices.extend_from_slice(&[c_idx, i0, i1]);
                pad_b.push_quad(
                    (to_world(p_in0, 2.2), [0.0, 0.0]),
                    (to_world(p_in1, 2.2), [1.0, 0.0]),
                    (to_world(p_out1, 2.2), [1.0, 1.0]),
                    (to_world(p_out0, 2.2), [0.0, 1.0]),
                    up,
                    [75, 245, 255, 255],
                );
            }
        }

        Self {
            seed: track.seed,
            biome,
            sky_dome,
            stars_model,
            ground,
            chunks,
            boost_pads: pad_b.build_model(shader, None),
            gantry_pos,
            gantry_yaw,
            gantry_scale: width * 0.54 * SCALE,
            chevrons,
            landmarks,
        }
    }
}

fn build_sky_dome(look: &BiomeLook, shader: Shader) -> Option<Model> {
    let mut b = MeshBuilder::default();
    let sides = 32usize;
    let r = 285.0;
    let top = [look.sky_top.r as f32, look.sky_top.g as f32, look.sky_top.b as f32];
    let hz = [
        look.sky_horizon[0] * 255.0,
        look.sky_horizon[1] * 255.0,
        look.sky_horizon[2] * 255.0,
    ];
    let sun_len = (look.sun_dir[0] * look.sun_dir[0]
        + look.sun_dir[1] * look.sun_dir[1]
        + look.sun_dir[2] * look.sun_dir[2])
        .sqrt()
        .max(0.001);
    let sx = look.sun_dir[0] / sun_len;
    let sy = look.sun_dir[1] / sun_len;
    let sz = look.sun_dir[2] / sun_len;

    // 5 smooth atmospheric elevation bands + subtle directional sun atmospheric scattering glow!
    let bands: [(f32, f32); 5] = [(-40.0, 0.0), (2.0, 0.0), (22.0, 0.28), (62.0, 0.70), (165.0, 1.0)];
    let sky_col = |x: f32, y: f32, z: f32, t: f32| -> [u8; 4] {
        let dl = (x * x + y * y + z * z).sqrt().max(1.0);
        let dot_sun = ((x / dl) * sx + (y / dl) * sy + (z / dl) * sz).max(0.0);
        let glow = dot_sun * dot_sun * dot_sun * 58.0;
        let haze = (1.0 - (t - 0.14).abs() * 4.5).max(0.0) * 18.0;
        [
            (hz[0] + (top[0] - hz[0]) * t + glow * 1.10 + haze).clamp(0.0, 255.0) as u8,
            (hz[1] + (top[1] - hz[1]) * t + glow * 0.96 + haze).clamp(0.0, 255.0) as u8,
            (hz[2] + (top[2] - hz[2]) * t + glow * 0.72 + haze * 1.1).clamp(0.0, 255.0) as u8,
            255,
        ]
    };

    for pair in bands.windows(2) {
        let ((y0, t0), (y1, t1)) = (pair[0], pair[1]);
        for i in 0..sides {
            let a0 = i as f32 * TAU / sides as f32;
            let a1 = (i + 1) as f32 * TAU / sides as f32;
            let n = vec3(-a0.cos(), 0.0, -a0.sin());
            let (x0, z0) = (a0.cos() * r, a0.sin() * r);
            let (x1, z1) = (a1.cos() * r, a1.sin() * r);
            let i0 = b.push_vertex(vec3(x0, y0, z0), n, [0.0, 0.0], sky_col(x0, y0, z0, t0));
            let i1 = b.push_vertex(vec3(x1, y0, z1), n, [1.0, 0.0], sky_col(x1, y0, z1, t0));
            let i2 = b.push_vertex(vec3(x1, y1, z1), n, [1.0, 1.0], sky_col(x1, y1, z1, t1));
            let i3 = b.push_vertex(vec3(x0, y1, z0), n, [0.0, 1.0], sky_col(x0, y1, z0, t1));
            b.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
        }
    }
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

fn populate_landmarks(track: &Track, biome: Biome) -> Vec<Landmark> {
    let width = track.width;
    let mut rng = track.seed ^ 0x51ab_1e55;
    let mut next_f = || {
        rng = hash(rng.wrapping_add(0x9e37_79b9_7f4a_7c15));
        (rng >> 40) as f32 / 16_777_216.0
    };
    let mut placed: Vec<(Vec2, f32)> = Vec::new();
    let mut landmarks = Vec::new();

    let mut try_place = |pos: Vec2, radius: f32| -> bool {
        if track.nearest(pos).1 < width * 0.92 + radius {
            return false;
        }
        if placed.iter().any(|&(q, qr)| (q - pos).len() < (qr + radius) * 0.95) {
            return false;
        }
        placed.push((pos, radius));
        true
    };

    for (pts, closed) in track.paths() {
        let segs = pts.len().saturating_sub(usize::from(!closed));
        for i in (0..segs).step_by(3) {
            let dir = (pts[(i + 1) % pts.len()] - pts[i]).norm();
            let normal = Vec2::new(-dir.y, dir.x);
            for side in [-1.0f32, 1.0] {
                if next_f() < 0.24 {
                    continue;
                }
                let roll = (next_f() * 3.0) as u8;
                let kind = match (biome, roll) {
                    (Biome::Ocean, 1) => LandmarkKind::Turbine,
                    (Biome::Ocean, 2) => LandmarkKind::SeaRelay,
                    (Biome::Ocean, _) => LandmarkKind::SeaStack,
                    (Biome::Desert, 1) => LandmarkKind::DesertSpire,
                    (Biome::Desert, 2) => LandmarkKind::SolarArray,
                    (Biome::Desert, _) => LandmarkKind::DesertMesa,
                    (Biome::Orbit, 1) => LandmarkKind::Habitat,
                    (Biome::Orbit, 2) => LandmarkKind::SolarArray,
                    (Biome::Orbit, _) => LandmarkKind::Asteroid,
                };
                let radius = width * (0.48 + next_f() * 0.56);
                let position = pts[i]
                    + normal * (side * (width * (1.2 + next_f() * 1.9) + radius))
                    + dir * (width * (next_f() - 0.5));
                if !try_place(position, radius) {
                    continue;
                }
                let r3 = radius * SCALE;
                let h3 = width
                    * SCALE
                    * match kind {
                        LandmarkKind::Turbine => 2.1 + next_f() * 0.8,
                        LandmarkKind::Habitat => 1.8 + next_f() * 0.7,
                        LandmarkKind::SolarArray if biome == Biome::Desert => 0.75 + next_f() * 0.3,
                        LandmarkKind::SolarArray => 1.6 + next_f() * 0.5,
                        _ => 1.0 + next_f() * 1.1,
                    };
                let base_y = match kind {
                    LandmarkKind::Habitat => DECK_ELEVATION + h3 * 0.45,
                    LandmarkKind::Asteroid => DECK_ELEVATION + (next_f() - 0.35) * 6.0,
                    LandmarkKind::SolarArray if biome == Biome::Orbit => DECK_ELEVATION - 1.2,
                    _ => 0.0,
                };
                let scale = match kind {
                    LandmarkKind::Turbine => vec3(h3, h3, h3),
                    LandmarkKind::Habitat => vec3(r3, r3, r3),
                    LandmarkKind::Asteroid => vec3(r3, r3 * 0.9, r3),
                    _ => vec3(r3, h3, r3),
                };
                landmarks.push(Landmark {
                    pos: vec3(position.x * SCALE, base_y, position.y * SCALE),
                    yaw_deg: -(dir.y.atan2(dir.x) + TAU * 0.25).to_degrees(),
                    scale,
                    kind,
                    phase: next_f() * TAU,
                });
            }
        }
    }

    // Large horizon hero formations around the circuit perimeter.
    for i in (0..track.points.len()).step_by(8) {
        let dir = (track.points[(i + 1) % track.points.len()] - track.points[i]).norm();
        let normal = Vec2::new(-dir.y, dir.x);
        let side = if i % 16 == 0 { -1.0 } else { 1.0 };
        let position = track.points[i] + normal * (side * width * (5.2 + next_f() * 2.8));
        let radius = width * (1.5 + next_f() * 1.2);
        if !try_place(position, radius) {
            continue;
        }
        let r3 = radius * SCALE;
        let h3 = width * SCALE * (2.0 + next_f() * 1.6);
        let kind = match biome {
            Biome::Ocean => LandmarkKind::SeaStack,
            Biome::Desert => LandmarkKind::DesertMesa,
            Biome::Orbit => LandmarkKind::Asteroid,
        };
        let y = if biome == Biome::Orbit {
            DECK_ELEVATION + (next_f() - 0.4) * 14.0
        } else {
            0.0
        };
        landmarks.push(Landmark {
            pos: vec3(position.x * SCALE, y, position.y * SCALE),
            yaw_deg: next_f() * 360.0,
            scale: vec3(r3, h3, r3),
            kind,
            phase: next_f() * TAU,
        });
    }

    landmarks
}
