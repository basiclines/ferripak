use super::meshes::Palette;

pub fn for_stage(stage: u8, wave: u8) -> Palette {
    let palettes = [
        Palette {
            sky: 0x10252b,
            floor: 0x294a43,
            grid: 0x91c9b2,
            hedge: 0x39705d,
            hedge_light: 0x528a70,
            frame: 0xa8c6b5,
            accent: 0x72e5bd,
            gate_open: 0xffd989,
            dew: 0xffe890,
            ribbon: 0x84f2d1,
            sprite: 0x705a91,
            sprite_wing: 0xb18cc5,
            moth: 0xe9f4d0,
            wing: 0xb1f1d0,
            warden: 0x626677,
            plant: 0x67a982,
            dim: 0x617c73,
        },
        Palette {
            sky: 0x1b2440,
            floor: 0x353c60,
            grid: 0xb0a9eb,
            hedge: 0x4a507a,
            hedge_light: 0x686b95,
            frame: 0xbab9e8,
            accent: 0xc3a3ff,
            gate_open: 0xffda9b,
            dew: 0xffd98f,
            ribbon: 0xb9a0ff,
            sprite: 0x795b9f,
            sprite_wing: 0xc39cda,
            moth: 0xf0e8ff,
            wing: 0xcbb2ff,
            warden: 0x5d526d,
            plant: 0x8d8dc0,
            dim: 0x6a6384,
        },
        Palette {
            sky: 0x25292c,
            floor: 0x3c514b,
            grid: 0xb1c9b7,
            hedge: 0x526d61,
            hedge_light: 0x6f8978,
            frame: 0xc0c9b8,
            accent: 0xffa777,
            gate_open: 0xa9f0c2,
            dew: 0xfbd79e,
            ribbon: 0xffb18a,
            sprite: 0x895365,
            sprite_wing: 0xd27d79,
            moth: 0xf3edcf,
            wing: 0xe5c99d,
            warden: 0x665159,
            plant: 0xa4ad7a,
            dim: 0x6a7569,
        },
    ];
    let index = (usize::from(stage.max(1)) + usize::from(wave.max(1)) - 2) % palettes.len();
    palettes[index]
}

pub fn linear(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((color >> shift) & 255) as f32 / 255.0).powf(2.2))
}
