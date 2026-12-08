use super::QualityTier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldPalette {
    pub sky: [u8; 3],
    pub horizon: [u8; 3],
    pub apron: [u8; 3],
    pub road: [u8; 3],
    pub median: [u8; 3],
    pub river: [u8; 3],
    pub bank: [u8; 3],
    pub beacon: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightingFrame {
    pub ambient: f32,
    pub directional: [f32; 3],
    pub key_color: [u8; 3],
    pub rim_color: [u8; 3],
    pub point_lights: u8,
    pub fog_near: f32,
    pub fog_far: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneryProp {
    pub kind: SceneryKind,
    pub x: f32,
    pub z: f32,
    pub height: f32,
    pub emissive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneryKind {
    HorizonSpire,
    FreightArch,
    RiverPylon,
}

pub(super) fn scenery() -> [SceneryProp; 5] {
    [
        SceneryProp {
            kind: SceneryKind::HorizonSpire,
            x: -3.2,
            z: 17.0,
            height: 7.0,
            emissive: false,
        },
        SceneryProp {
            kind: SceneryKind::HorizonSpire,
            x: 14.2,
            z: 15.5,
            height: 9.0,
            emissive: false,
        },
        SceneryProp {
            kind: SceneryKind::FreightArch,
            x: 5.0,
            z: 13.0,
            height: 2.4,
            emissive: true,
        },
        SceneryProp {
            kind: SceneryKind::RiverPylon,
            x: -0.65,
            z: 9.0,
            height: 1.8,
            emissive: true,
        },
        SceneryProp {
            kind: SceneryKind::RiverPylon,
            x: 11.65,
            z: 10.0,
            height: 1.4,
            emissive: true,
        },
    ]
}

pub(super) fn palette_for_stage(stage: u8) -> WorldPalette {
    match stage % 4 {
        1 => WorldPalette {
            sky: [8, 18, 31],
            horizon: [19, 53, 73],
            apron: [28, 48, 61],
            road: [36, 44, 52],
            median: [41, 77, 76],
            river: [8, 48, 68],
            bank: [45, 80, 91],
            beacon: [103, 239, 218],
        },
        2 => WorldPalette {
            sky: [17, 15, 35],
            horizon: [62, 35, 83],
            apron: [49, 37, 64],
            road: [47, 42, 59],
            median: [74, 59, 91],
            river: [16, 43, 82],
            bank: [80, 77, 128],
            beacon: [255, 195, 106],
        },
        3 => WorldPalette {
            sky: [29, 15, 24],
            horizon: [101, 43, 53],
            apron: [71, 37, 46],
            road: [56, 38, 42],
            median: [101, 60, 53],
            river: [20, 43, 66],
            bank: [96, 65, 69],
            beacon: [255, 142, 113],
        },
        _ => WorldPalette {
            sky: [8, 24, 34],
            horizon: [19, 70, 87],
            apron: [25, 53, 67],
            road: [32, 48, 57],
            median: [34, 86, 79],
            river: [6, 62, 83],
            bank: [42, 92, 102],
            beacon: [117, 244, 202],
        },
    }
}

pub(super) fn lighting_for(stage: u8, tier: QualityTier) -> LightingFrame {
    let warm = stage % 3 == 0;
    LightingFrame {
        ambient: match tier {
            QualityTier::Low => 0.36,
            QualityTier::Medium => 0.32,
            QualityTier::High => 0.29,
            QualityTier::Ultra => 0.42,
        },
        directional: [-0.48, 0.82, 0.31],
        key_color: if warm {
            [255, 183, 142]
        } else {
            [170, 226, 255]
        },
        rim_color: if warm {
            [255, 103, 112]
        } else {
            [80, 239, 230]
        },
        point_lights: match tier {
            QualityTier::Low | QualityTier::Medium => 0,
            QualityTier::High | QualityTier::Ultra => 4,
        },
        fog_near: 13.0,
        fog_far: if tier == QualityTier::Ultra {
            27.0
        } else {
            23.0
        },
    }
}
