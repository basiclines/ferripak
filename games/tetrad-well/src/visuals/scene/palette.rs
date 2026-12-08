#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub sky: u32,
    pub floor: u32,
    pub rail: u32,
    pub block: u32,
    pub accent: u32,
    pub light: u32,
}

pub(super) fn palette(stage: u16) -> Palette {
    match stage % 4 {
        0 => Palette {
            sky: 0x091b26,
            floor: 0x162a35,
            rail: 0x507987,
            block: 0x819da0,
            accent: 0x57e0d0,
            light: 0x81fff0,
        },
        1 => Palette {
            sky: 0x20170f,
            floor: 0x38271a,
            rail: 0x98734a,
            block: 0xc49b62,
            accent: 0xffc36d,
            light: 0xffe6a3,
        },
        2 => Palette {
            sky: 0x111329,
            floor: 0x22243e,
            rail: 0x626898,
            block: 0x8c91c5,
            accent: 0xaaa4ff,
            light: 0xd7d1ff,
        },
        _ => Palette {
            sky: 0x211323,
            floor: 0x382338,
            rail: 0x916184,
            block: 0xb77b9d,
            accent: 0xff84bb,
            light: 0xffc2dc,
        },
    }
}

pub(super) fn rgb_linear(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((rgb >> shift) & 255) as f32 / 255.0).powf(2.2))
}
