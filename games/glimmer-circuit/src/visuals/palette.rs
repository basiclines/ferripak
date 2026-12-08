use super::meshes::Palette;

pub fn for_stage(stage: u8, wave: u8) -> Palette {
    let palettes = [
        Palette {
            sky: 0x08191e,
            floor: 0x17302e,
            grid: 0x71a89a,
            hedge: 0x285248,
            hedge_light: 0x38695a,
            frame: 0x77998e,
            accent: 0x72e5bd,
            gate_open: 0xffd989,
            dew: 0xffe890,
            ribbon: 0x84f2d1,
            sprite: 0x463b68,
            sprite_wing: 0x8e719e,
            moth: 0xd7e9c2,
            wing: 0x93d8ba,
            warden: 0x313341,
            plant: 0x498769,
            dim: 0x3c5350,
        },
        Palette {
            sky: 0x10162a,
            floor: 0x242a45,
            grid: 0x8981c2,
            hedge: 0x373c60,
            hedge_light: 0x555477,
            frame: 0x9796c2,
            accent: 0xc3a3ff,
            gate_open: 0xffda9b,
            dew: 0xffd98f,
            ribbon: 0xb9a0ff,
            sprite: 0x593f76,
            sprite_wing: 0xa579b6,
            moth: 0xe7d8ff,
            wing: 0xb9a0e8,
            warden: 0x393246,
            plant: 0x7474a0,
            dim: 0x49455e,
        },
        Palette {
            sky: 0x151b20,
            floor: 0x293736,
            grid: 0x86a9a0,
            hedge: 0x3c5550,
            hedge_light: 0x55716a,
            frame: 0x91a99e,
            accent: 0xffa777,
            gate_open: 0xa9f0c2,
            dew: 0xfbd79e,
            ribbon: 0xffb18a,
            sprite: 0x703e4f,
            sprite_wing: 0xb96966,
            moth: 0xe8e5c7,
            wing: 0xd7b68d,
            warden: 0x43343a,
            plant: 0x8a9567,
            dim: 0x4c5751,
        },
    ];
    let index = (usize::from(stage.max(1)) + usize::from(wave.max(1)) - 2) % palettes.len();
    palettes[index]
}

pub fn linear(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((color >> shift) & 255) as f32 / 255.0).powf(2.2))
}
