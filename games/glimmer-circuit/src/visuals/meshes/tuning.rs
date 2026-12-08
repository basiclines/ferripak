pub(super) mod geometry {
    pub const UNIT: f32 = 1.0;
    pub const PLANE_SUBDIVISIONS: i32 = 1;
    pub const SPHERE_RADIUS: f32 = 0.5;
    pub const SPHERE_RINGS: i32 = 10;
    pub const SPHERE_SLICES: i32 = 14;
    pub const CYLINDER_RADIUS: f32 = 0.5;
    pub const CYLINDER_HEIGHT: f32 = 1.0;
    pub const CYLINDER_SLICES: i32 = 8;

    pub const SHADOW_HEIGHT: f32 = 0.018;
    pub const SHADOW_THICKNESS: f32 = 1.0;
    pub const SHADOW_DEPTH_RATIO: f32 = 0.72;

    pub const GATE_OPEN_GAP: f32 = 0.7;
    pub const CLOSED_GATE_GAP: f32 = 0.0;
    pub const GATE_POST_OFFSET: f32 = 0.44;
    pub const GATE_POST_HEIGHT: f32 = 1.12;
    pub const GATE_POST_RADIUS: f32 = 0.14;
    pub const GATE_HEADER_HEIGHT: f32 = 1.09;
    pub const GATE_HEADER_WIDTH: f32 = 1.15;
    pub const GATE_HEADER_THICKNESS: f32 = 0.13;
    pub const GATE_HEADER_DEPTH: f32 = 0.15;
    pub const GATE_INDICATOR_BASE: f32 = 0.34;
    pub const GATE_INDICATOR_SPACING: f32 = 0.25;
    pub const GATE_INDICATOR_DEPTH: f32 = 0.14;
    pub const GATE_INDICATOR_RADIUS: f32 = 0.11;
    pub const GATE_PULSE_HEIGHT: f32 = 0.68;

    pub const DEW_RADIUS_BASE: f32 = 0.22;
    pub const DEW_RADIUS_AMPLITUDE: f32 = 0.045;
    pub const DEW_HEIGHT_RATIO: f32 = 1.35;
    pub const DEW_GLOW_SCALE: f32 = 1.8;

    pub const RIBBON_CENTER_HEIGHT: f32 = 0.09;
    pub const RIBBON_THICKNESS: f32 = 0.07;
    pub const RIBBON_LATERAL_THICKNESS: f32 = 0.12;
    pub const RIBBON_CAP_HEIGHT: f32 = 0.14;
    pub const RIBBON_CAP_RADIUS: f32 = 0.16;

    pub const SPRITE_BODY_WIDTH: f32 = 0.34;
    pub const SPRITE_BODY_HEIGHT: f32 = 0.42;
    pub const SPRITE_WING_OFFSET: f32 = 0.3;
    pub const SPRITE_WING_HEIGHT: f32 = 0.08;
    pub const SPRITE_WING_LENGTH: f32 = 0.42;
    pub const SPRITE_WING_THICKNESS: f32 = 0.045;
    pub const SPRITE_WING_LOW_SPAN: f32 = 0.22;
    pub const SPRITE_WING_HIGH_SPAN: f32 = 0.36;
    pub const SPRITE_EYE_HEIGHT: f32 = 0.32;
    pub const SPRITE_EYE_RADIUS: f32 = 0.075;

    pub const MOTH_BODY_WIDTH: f32 = 0.25;
    pub const MOTH_BODY_HEIGHT: f32 = 0.20;
    pub const MOTH_BODY_LENGTH: f32 = 0.34;
    pub const MOTH_EYE_OFFSET: f32 = 0.23;
    pub const MOTH_EYE_HEIGHT: f32 = -0.025;
    pub const MOTH_EYE_RADIUS: f32 = 0.13;
    pub const MOTH_WING_ROOT_X: f32 = -0.07;
    pub const MOTH_WING_ROOT_Y: f32 = 0.07;
    pub const MOTH_WING_ROOT_Z: f32 = 0.19;
    pub const MOTH_WING_CENTER_X: f32 = -0.12;
    pub const MOTH_WING_CENTER_Z: f32 = 0.34;
    pub const MOTH_WING_LENGTH: f32 = 0.40;
    pub const MOTH_WING_THICKNESS: f32 = 0.035;
    pub const MOTH_WING_LOW_SPAN: f32 = 0.58;
    pub const MOTH_WING_HIGH_SPAN: f32 = 0.72;
    pub const MOTH_WING_TIP_X: f32 = -0.28;
    pub const MOTH_WING_TIP_Y: f32 = 0.01;
    pub const MOTH_WING_TIP_Z: f32 = 0.57;
    pub const MOTH_WING_TIP_WIDTH: f32 = 0.19;
    pub const MOTH_WING_TIP_THICKNESS: f32 = 0.035;
    pub const MOTH_WING_TIP_LENGTH: f32 = 0.24;
    pub const MOTH_ANTENNA_X: f32 = 0.16;
    pub const MOTH_ANTENNA_BASE_Y: f32 = 0.17;
    pub const MOTH_ANTENNA_RADIUS: f32 = 0.025;
    pub const MOTH_ANTENNA_HEIGHT: f32 = 0.20;
    pub const MOTH_ANTENNA_TIP_X: f32 = 0.20;
    pub const MOTH_ANTENNA_TIP_Y: f32 = 0.25;
    pub const MOTH_ANTENNA_TIP_RADIUS: f32 = 0.055;

    pub const WARDEN_BODY_OFFSET: f32 = 1.0;
    pub const WARDEN_BODY_WIDTH: f32 = 0.68;
    pub const WARDEN_BODY_HEIGHT: f32 = 0.82;
    pub const WARDEN_BODY_DEPTH: f32 = 0.58;
    pub const WARDEN_PLATE_CENTER_INDEX: f32 = 1.0;
    pub const WARDEN_PLATE_SPACING: f32 = 0.48;
    pub const WARDEN_PLATE_HEIGHT: f32 = 0.3;
    pub const WARDEN_PLATE_OFFSET: f32 = 0.55;
    pub const WARDEN_PLATE_WIDTH: f32 = 0.36;
    pub const WARDEN_PLATE_THICKNESS: f32 = 0.32;
    pub const WARDEN_PLATE_DEPTH: f32 = 0.08;
    pub const WARDEN_EYE_HEIGHT: f32 = 0.7;
    pub const WARDEN_EYE_RADIUS: f32 = 0.14;
}

pub(super) mod animation {
    pub const GATE_PULSE_BASE: f32 = 0.18;
    pub const GATE_PULSE_RATE: f32 = 0.08;
    pub const GATE_PULSE_AMPLITUDE: f32 = 0.08;

    pub const DEW_PHASE_RATE: f32 = 0.055;
    pub const DEW_PHASE_OFFSET: f32 = 1.7;
    pub const DEW_HOVER_BASE: f32 = 0.62;
    pub const DEW_HOVER_AMPLITUDE: f32 = 0.07;

    pub const SPRITE_PHASE_RATE: f32 = 0.06;
    pub const SPRITE_PHASE_OFFSET: f32 = 2.1;
    pub const SPRITE_HOVER_BASE: f32 = 0.46;
    pub const SPRITE_HOVER_AMPLITUDE: f32 = 0.08;

    pub const MOTH_BOB_BASE: f32 = 0.68;
    pub const MOTH_BOB_RATE: f32 = 0.12;
    pub const MOTH_BOB_AMPLITUDE: f32 = 0.035;
    pub const MOTH_WING_RATE: f32 = 0.32;
    pub const MOTH_WING_ANGLE: f32 = 10.0;
    pub const MOTH_ULTRA_WING_ANGLE: f32 = 20.0;

    pub const WARDEN_BOB_BASE: f32 = 0.72;
    pub const WARDEN_BOB_RATE: f32 = 0.045;
    pub const WARDEN_BOB_AMPLITUDE: f32 = 0.05;
}

pub(super) mod fx {
    pub const COLOR_ALPHA_MAX: f32 = 255.0;
    pub const GATE_ALPHA: u8 = 220;
    pub const GATE_PULSE_ALPHA: u8 = 90;
    pub const DEW_GLOW_ALPHA: u8 = 36;
    pub const RIBBON_ALPHA_MAX: f32 = 220.0;
    pub const SPRITE_WING_ALPHA: u8 = 215;
    pub const MOTH_WING_ALPHA: u8 = 225;
    pub const MOTH_WING_TIP_ALPHA: u8 = 180;
}

pub(super) mod world {
    pub const OPAQUE_ALPHA: u8 = 255;
    pub const FLOOR_ALPHA: u8 = 178;
    pub const HEDGE_CENTER_HEIGHT: f32 = 0.28;
    pub const HEDGE_WIDTH: f32 = 0.9;
    pub const HEDGE_HEIGHT: f32 = 0.56;
    pub const HEDGE_CROWN_HEIGHT: f32 = 0.59;
    pub const HEDGE_CROWN_WIDTH: f32 = 0.66;
    pub const HEDGE_CROWN_THICKNESS: f32 = 0.035;
    pub const GRID_HEIGHT: f32 = 0.014;
    pub const GRID_ALPHA: u8 = 42;
    pub const GRID_THICKNESS: f32 = 0.012;

    pub const GLASSHOUSE_PULSE_BASE: f32 = 0.72;
    pub const GLASSHOUSE_PULSE_RATE: f32 = 0.025;
    pub const GLASSHOUSE_PULSE_AMPLITUDE: f32 = 0.28;
    pub const GLASSHOUSE_FRAME_ALPHA: u8 = 220;
    pub const GLASSHOUSE_CORNER_X: f32 = 12.0;
    pub const GLASSHOUSE_CORNER_Z: f32 = 11.0;
    pub const GLASSHOUSE_POST_HEIGHT: f32 = 2.4;
    pub const GLASSHOUSE_POST_RADIUS: f32 = 0.16;
    pub const GLASSHOUSE_POST_CENTER_HEIGHT: f32 = 1.2;
    pub const GLASSHOUSE_CAP_HEIGHT: f32 = 2.46;
    pub const GLASSHOUSE_CAP_WIDTH: f32 = 0.28;
    pub const GLASSHOUSE_CAP_HEIGHT_SCALE: f32 = 0.18;
    pub const GLASSHOUSE_BEAM_HEIGHT: f32 = 2.34;
    pub const GLASSHOUSE_BEAM_SPAN: f32 = 24.0;
    pub const GLASSHOUSE_BEAM_DEPTH: f32 = 22.0;
    pub const GLASSHOUSE_BEAM_THICKNESS: f32 = 0.16;
    pub const GLASSHOUSE_RIB_ALPHA: f32 = 90.0;
    pub const GLASSHOUSE_RIB_X: f32 = 12.0;
    pub const GLASSHOUSE_RIB_HEIGHT: f32 = 1.25;
    pub const GLASSHOUSE_RIB_SIZE_HEIGHT: f32 = 2.2;
    pub const GLASSHOUSE_RIB_THICKNESS: f32 = 0.025;
    pub const GLASSHOUSE_RIB_SPAN: f32 = 20.0;

    pub const GARDEN_PROP_OFFSETS: [f32; 5] = [-7.0, -3.5, 0.0, 3.5, 7.0];
    pub const GARDEN_STEM_X: f32 = 11.75;
    pub const GARDEN_STEM_HEIGHT: f32 = 0.35;
    pub const GARDEN_STEM_RADIUS: f32 = 0.07;
    pub const GARDEN_STEM_LENGTH: f32 = 0.7;
    pub const GARDEN_LEAF_X: f32 = 11.4;
    pub const GARDEN_LEAF_HEIGHT: f32 = 0.66;
    pub const GARDEN_LEAF_WIDTH: f32 = 0.36;
    pub const GARDEN_LEAF_THICKNESS: f32 = 0.14;
    pub const GARDEN_LEAF_LENGTH: f32 = 0.22;
    pub const GARDEN_PROP_ALPHA: u8 = 205;
    pub const GARDEN_STEM_ALPHA: u8 = 210;
}
