//! Loads the compact SL32 binary mesh bundle (`assets/models.bin`) and QOI 512x512 RGBA ship
//! livery textures (`assets/ship_textures.bin`), building full hardware mipmap chains for VC4.

use std::collections::HashMap;

use raylib::*;

use crate::qoi;

const MODELS_BIN: &[u8] = include_bytes!("../assets/models.bin");
const SHIP_TEX_BIN: &[u8] = include_bytes!("../assets/ship_textures.bin");

pub struct AssetLibrary {
    pub ships: [Model; 8],
    pub hangar_bay: Model,
    pub gantry_arch: Model,
    pub chevron_pylon: Model,
    pub pickup_pad: Model,
    pub pickup_crystal: Model,
    pub weapon_seeker: Model,
    pub weapon_mine: Model,
    pub turbine_tower: Model,
    pub turbine_rotor: Model,
    pub sea_relay: Model,
    pub sea_stack: Model,
    pub desert_mesa: Model,
    pub desert_spire: Model,
    pub solar_array: Model,
    pub habitat_ring: Model,
    pub habitat_core: Model,
    pub asteroid: Model,
}

impl AssetLibrary {
    pub fn load(shader: Shader, metal_detail: Texture) -> Self {
        let mut by_name = parse_sl32(MODELS_BIN, shader);
        let take_from = |map: &mut HashMap<String, Model>, name: &str| {
            map.remove(name)
                .unwrap_or_else(|| panic!("missing SL32 mesh: {name}"))
        };
        let take_metal = |map: &mut HashMap<String, Model>, name: &str| {
            let mut m = take_from(map, name);
            m.set_texture(MATERIAL_MAP_DIFFUSE, metal_detail);
            m
        };

        let ship_qois = qoi::parse_qpak(SHIP_TEX_BIN);
        assert_eq!(ship_qois.len(), 8, "expected 8 ship livery textures");
        let ship_names = [
            "ship_0_opus",
            "ship_1_astra",
            "ship_2_inkling",
            "ship_3_qwen",
            "ship_4_glm",
            "ship_5_gemini",
            "ship_6_deepseek",
            "ship_7_grok",
        ];
        let mut ships = Vec::with_capacity(8);
        for (name, blob) in ship_names.iter().zip(ship_qois.iter()) {
            let (w, h, ch, px) = qoi::decode_qoi(blob);
            assert_eq!(ch, 4, "ship livery must be RGBA");
            let (chain, levels) = qoi::build_mipmaps(w, h, 4, &px);
            let tex = load_texture_rgba(w as i32, h as i32, &chain, levels);
            // BILINEAR with mipmaps > 1 selects GL_LINEAR_MIPMAP_NEAREST: crisp mip anti-aliasing at 2x VC4 TMU speed!
            SetTextureFilter(tex, TEXTURE_FILTER_BILINEAR);
            SetTextureWrap(tex, TEXTURE_WRAP_CLAMP);
            let mut m = take_from(&mut by_name, name);
            m.set_texture(MATERIAL_MAP_DIFFUSE, tex);
            ships.push(m);
        }

        Self {
            ships: ships.try_into().unwrap(),
            hangar_bay: take_metal(&mut by_name, "hangar_bay"),
            gantry_arch: take_metal(&mut by_name, "gantry_arch"),
            chevron_pylon: take_metal(&mut by_name, "chevron_pylon"),
            pickup_pad: take_metal(&mut by_name, "pickup_pad"),
            pickup_crystal: take_from(&mut by_name, "pickup_crystal"),
            weapon_seeker: take_metal(&mut by_name, "weapon_seeker"),
            weapon_mine: take_metal(&mut by_name, "weapon_mine"),
            turbine_tower: take_metal(&mut by_name, "prop_turbine_tower"),
            turbine_rotor: take_metal(&mut by_name, "prop_turbine_rotor"),
            sea_relay: take_metal(&mut by_name, "prop_sea_relay"),
            sea_stack: take_from(&mut by_name, "prop_sea_stack"),
            desert_mesa: take_from(&mut by_name, "prop_desert_mesa"),
            desert_spire: take_from(&mut by_name, "prop_desert_spire"),
            solar_array: take_metal(&mut by_name, "prop_solar_array"),
            habitat_ring: take_metal(&mut by_name, "prop_habitat_ring"),
            habitat_core: take_metal(&mut by_name, "prop_habitat_core"),
            asteroid: take_from(&mut by_name, "prop_asteroid"),
        }
    }
}

fn parse_sl32(data: &[u8], shader: Shader) -> HashMap<String, Model> {
    assert!(&data[0..4] == b"SL32", "invalid SL32 header");
    let mut cur = 4usize;
    let count = u16::from_le_bytes([data[cur], data[cur + 1]]) as usize;
    cur += 2;
    let mut map = HashMap::with_capacity(count);

    for _ in 0..count {
        let name_len = data[cur] as usize;
        cur += 1;
        let name = std::str::from_utf8(&data[cur..cur + name_len])
            .expect("ascii mesh name")
            .to_string();
        cur += name_len;

        let vert_count = u32::from_le_bytes(data[cur..cur + 4].try_into().unwrap()) as usize;
        cur += 4;
        let index_count = u32::from_le_bytes(data[cur..cur + 4].try_into().unwrap()) as usize;
        cur += 4;

        let mut positions = Vec::with_capacity(vert_count * 3);
        let mut normals = Vec::with_capacity(vert_count * 3);
        let mut texcoords = Vec::with_capacity(vert_count * 2);
        let mut colors = Vec::with_capacity(vert_count * 4);

        for _ in 0..vert_count {
            let x = f32::from_le_bytes(data[cur..cur + 4].try_into().unwrap());
            let y = f32::from_le_bytes(data[cur + 4..cur + 8].try_into().unwrap());
            let z = f32::from_le_bytes(data[cur + 8..cur + 12].try_into().unwrap());
            let nx = data[cur + 12] as i8 as f32 / 127.0;
            let ny = data[cur + 13] as i8 as f32 / 127.0;
            let nz = data[cur + 14] as i8 as f32 / 127.0;
            let _rough_emit = data[cur + 15];
            let u = u16::from_le_bytes([data[cur + 16], data[cur + 17]]) as f32 / 65535.0;
            let v = u16::from_le_bytes([data[cur + 18], data[cur + 19]]) as f32 / 65535.0;
            let rgba = &data[cur + 20..cur + 24];
            cur += 24;

            positions.extend_from_slice(&[x, y, z]);
            normals.extend_from_slice(&[nx, ny, nz]);
            texcoords.extend_from_slice(&[u, v]);
            colors.extend_from_slice(rgba);
        }

        let mut indices = Vec::with_capacity(index_count);
        for _ in 0..index_count {
            indices.push(u16::from_le_bytes([data[cur], data[cur + 1]]));
            cur += 2;
        }

        let mesh = upload_mesh(&positions, &normals, &texcoords, Some(&colors), Some(&indices));
        let mut model = LoadModelFromMesh(mesh);
        model.set_shader(shader);
        map.insert(name, model);
    }

    map
}
