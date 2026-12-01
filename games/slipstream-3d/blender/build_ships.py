"""Models all 8 mature Wipeout HD Fury / F1-aerospace AG-craft ships in Blender 5.2+ directly
from the industrial-design concept sheets, renders multi-angle studio inspection sheets, and
exports compact SL3D geometry."""

import json
import math
import os
import sys
import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(__file__))
from common import (
    PartBuilder, MAT_CARBON, MAT_CARBON_MID, MAT_GUNMETAL, MAT_TITANIUM, MAT_ALUMINUM,
    MAT_GLASS, MAT_COPPER_VENT, MAT_GLOW_PLASMA, MAT_GLOW_CYAN,
    MAT_GLOW_AMBER, MAT_GLOW_WHITE, clear_scene, setup_studio, add_camera_aimed, render_to,
)

# All ships share mature razor-low proportions: length ~2.36 (X in [-1.14, +1.24]), height ~0.19.


def build_ship_0_opus() -> PartBuilder:
    """OPUS — Matte Terracotta Ceramic, Raw Carbon & Warm Titanium swept-delta stealth spear."""
    b = PartBuilder("ship_0_opus")
    m_main = b.mat(0xA85434, gloss=10)      # Matte terracotta ceramic
    m_champ = b.mat(0x9E8C72, gloss=11)     # Warm satin titanium
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_metal = b.mat(*MAT_GUNMETAL)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_amber = b.mat(*MAT_GLOW_AMBER)

    # Low matte carbon-fiber structural under-tray / monocoque spine
    b.loft_chined_hull([
        (-0.98, 0.0, 0.045, 0.28, 0.032, 0.025, 0.0, 0.72),
        (-0.35, 0.0, 0.048, 0.34, 0.036, 0.026, 0.0, 0.68),
        ( 0.45, 0.0, 0.042, 0.18, 0.030, 0.024, 0.0, 0.56),
        ( 1.20, 0.0, 0.028, 0.014, 0.012, 0.012, 0.0, 0.50),
    ], m_carb, smooth=False)

    # Razor-sharp terracotta ceramic upper nose & swept center fuselage
    b.loft_chined_hull([
        (-0.82, 0.0, 0.088, 0.18, 0.075, 0.035, 0.01, 0.52),
        (-0.22, 0.0, 0.095, 0.25, 0.085, 0.038, 0.01, 0.46),
        ( 0.32, 0.0, 0.084, 0.19, 0.068, 0.035, 0.00, 0.42),
        ( 0.80, 0.0, 0.062, 0.095, 0.038, 0.028, -0.01, 0.38),
        ( 1.24, 0.0, 0.036, 0.010, 0.009, 0.009, 0.00, 0.50),
    ], m_main, smooth=False)

    # Sculpted delta outer cowlings + warm champagne titanium flank armor plates
    b.add_airfoil_wing(-0.88, 0.36, -1.04, -0.46, 0.19, 0.54, 0.082, 0.062, 0.046, 0.014, m_main,
                       mirror=True, winglet_h=0.075, winglet_mat=m_carb_m, endplate_style=True)
    b.add_airfoil_wing(-0.76, 0.12, -0.94, -0.34, 0.20, 0.48, 0.104, 0.084, 0.026, 0.012, m_champ, mirror=True)
    # Forward F1-style front aero splitter canards
    b.add_airfoil_wing(0.56, 0.92, 0.40, 0.72, 0.07, 0.21, 0.044, 0.038, 0.016, 0.008, m_carb_m, mirror=True)

    b.add_intake_duct(-0.34, 0.08, 0.225, 0.076, 0.040, 0.028, m_carb_m, mirror=True)
    b.add_radiator_bay(-0.78, -0.34, 0.155, 0.13, 6, m_carb_m, b.mat(*MAT_COPPER_VENT))
    b.add_airbrakes(-0.82, -0.52, 0.34, 0.105, 0.11, m_carb_m, mirror=True)
    b.add_bargeboards(0.04, 0.44, 0.24, 0.056, 0.046, m_carb)
    b.add_ag_pads(0.64, -0.52, 0.24, 0.022)
    b.add_nose_pitot(1.24, 0.036)
    b.add_nav_strobes(-0.72, 0.555, 0.068)

    b.add_flush_canopy(-0.26, 0.44, 0.132, 0.072, 0.086, m_glass, m_carb, m_carb_m)
    b.add_box(Vector((-0.90, 0.0, 0.115)), Vector((0.02, 0.14, 0.010)), m_amber)

    b.add_stealth_nozzle(-1.12, -0.48, 0.21, 0.084, 0.088, 0.064, m_carb_m, m_carb, m_plasma,
                         mirror=True, hex_style=True)
    b.add_diffuser_fins(-1.02, 0.14, 0.040, 0.045, 5, m_metal)
    return b


def build_ship_1_astra() -> PartBuilder:
    """ASTRA — Rich British Racing Emerald, Carbon & Brushed Aluminum triple-hull aero catamaran."""
    b = PartBuilder("ship_1_astra")
    m_main = b.mat(0x1E6B4C, gloss=12)      # Rich readable British racing emerald
    m_alu = b.mat(0xC2CCD6, gloss=13)       # Crisp brushed aluminum spars & leading trims
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_white = b.mat(*MAT_GLOW_WHITE)

    b.loft_chined_hull([
        (-0.88, 0.0, 0.078, 0.095, 0.068, 0.042, 0.00, 0.46),
        (-0.20, 0.0, 0.086, 0.138, 0.078, 0.046, 0.01, 0.42),
        ( 0.38, 0.0, 0.076, 0.118, 0.064, 0.042, 0.00, 0.40),
        ( 0.86, 0.0, 0.056, 0.062, 0.036, 0.030, 0.00, 0.36),
        ( 1.24, 0.0, 0.036, 0.010, 0.009, 0.009, 0.00, 0.50),
    ], m_main, smooth=False)
    b.add_stripe([
        (-0.40, 0.034, 0.154, 0.008),
        ( 0.42, 0.036, 0.136, 0.008),
        ( 1.06, 0.012, 0.058, 0.005),
    ], m_alu)

    b.add_flush_canopy(-0.24, 0.44, 0.128, 0.068, 0.074, m_glass, m_carb, m_carb_m)

    for s in (-1.0, 1.0):
        b.loft_chined_hull([
            (-0.92, 0.39 * s, 0.080, 0.095, 0.068, 0.046, 0.00, 0.48),
            (-0.34, 0.41 * s, 0.078, 0.098, 0.066, 0.045, 0.01, 0.46),
            ( 0.24, 0.39 * s, 0.068, 0.076, 0.052, 0.038, 0.00, 0.44),
            ( 0.78, 0.37 * s, 0.050, 0.040, 0.028, 0.024, 0.00, 0.40),
            ( 1.12, 0.35 * s, 0.034, 0.009, 0.008, 0.008, 0.00, 0.50),
        ], m_main, smooth=False)
        b.loft_chined_hull([
            (-0.88, 0.39 * s, 0.042, 0.082, 0.020, 0.018, 0.0, 0.60),
            ( 0.20, 0.39 * s, 0.038, 0.064, 0.016, 0.016, 0.0, 0.60),
            ( 0.92, 0.36 * s, 0.030, 0.020, 0.010, 0.010, 0.0, 0.60),
        ], m_carb, smooth=False)
        # Brushed aluminum dorsal aero strip along each outboard pontoon
        b.loft_chined_hull([
            (-0.78, 0.39 * s, 0.144, 0.034, 0.009, 0.007, 0.0, 0.6),
            ( 0.16, 0.39 * s, 0.118, 0.028, 0.008, 0.006, 0.0, 0.6),
            ( 0.88, 0.365 * s, 0.066, 0.012, 0.005, 0.004, 0.0, 0.6),
        ], m_alu, smooth=False)
        b.add_airfoil_wing(-0.96, -0.44, -1.06, -0.74, 0.40 * s, 0.46 * s, 0.13, 0.24, 0.016, 0.007, m_alu, mirror=False)

    b.add_airfoil_wing(-0.62, -0.34, -0.70, -0.44, 0.08, 0.38, 0.088, 0.088, 0.024, 0.020, m_alu, mirror=True)
    b.add_airfoil_wing( 0.06,  0.26, -0.02,  0.16, 0.09, 0.37, 0.072, 0.072, 0.020, 0.016, m_carb_m, mirror=True)
    b.add_radiator_bay(-0.80, -0.38, 0.146, 0.085, 5, m_carb_m, m_alu)
    b.add_airbrakes(-0.82, -0.54, 0.39, 0.146, 0.085, m_carb_m, mirror=True)
    b.add_intake_duct(-0.18, 0.18, 0.39, 0.074, 0.046, 0.028, m_carb_m, mirror=True)
    b.add_ag_pads(0.62, -0.48, 0.39, 0.026)
    b.add_nose_pitot(1.24, 0.036)
    b.add_nav_strobes(-0.86, 0.495, 0.145)

    b.add_stealth_nozzle(-1.12, -0.58, 0.38, 0.082, 0.084, 0.062, m_carb_m, m_carb, m_plasma,
                         mirror=True, hex_style=True)
    b.add_box(Vector((-0.90, 0.0, 0.082)), Vector((0.06, 0.08, 0.014)), m_white)
    return b


def build_ship_2_inkling() -> PartBuilder:
    """INKLING — Satin Obsidian, Anodized Violet & Pale Ceramic forward-swept twin-boom wishbone."""
    b = PartBuilder("ship_2_inkling")
    m_main = b.mat(0x6C42AD, gloss=12)      # Readable anodized aerospace violet
    m_cream = b.mat(0xDFDCD4, gloss=11)     # Crisp pale ceramic racing livery
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_metal = b.mat(*MAT_GUNMETAL)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    b.loft_chined_hull([
        (-0.82, 0.0, 0.082, 0.14, 0.070, 0.036, 0.00, 0.50),
        (-0.22, 0.0, 0.090, 0.17, 0.080, 0.042, 0.01, 0.46),
        ( 0.30, 0.0, 0.080, 0.13, 0.062, 0.036, 0.00, 0.42),
        ( 0.68, 0.0, 0.056, 0.022, 0.018, 0.018, 0.00, 0.50),
    ], m_carb_m, smooth=False)
    b.add_flush_canopy(-0.24, 0.38, 0.128, 0.068, 0.080, m_glass, m_carb, m_main)

    for s in (-1.0, 1.0):
        b.loft_chined_hull([
            (-0.92, 0.34 * s, 0.088, 0.105, 0.072, 0.046, 0.01, 0.52),
            (-0.46, 0.44 * s, 0.090, 0.110, 0.072, 0.046, 0.01, 0.50),
            ( 0.06, 0.36 * s, 0.080, 0.095, 0.060, 0.042, 0.00, 0.46),
            ( 0.62, 0.25 * s, 0.058, 0.062, 0.038, 0.030, 0.00, 0.42),
            ( 1.20, 0.18 * s, 0.036, 0.010, 0.009, 0.009, 0.00, 0.50),
        ], m_main, smooth=False)
        b.loft_chined_hull([
            (-0.84, 0.31 * s, 0.050, 0.075, 0.024, 0.022, 0.0, 0.6),
            (-0.34, 0.38 * s, 0.048, 0.072, 0.024, 0.022, 0.0, 0.6),
            ( 0.36, 0.28 * s, 0.042, 0.048, 0.018, 0.018, 0.0, 0.6),
            ( 0.96, 0.20 * s, 0.032, 0.016, 0.010, 0.010, 0.0, 0.6),
        ], m_carb, smooth=False)
        # Bold pale-ceramic wishbone racing stripe so the twin scythe arms pop on asphalt
        b.loft_chined_hull([
            (-0.86, 0.36 * s, 0.156, 0.042, 0.011, 0.008, 0.0, 0.6),
            (-0.44, 0.46 * s, 0.158, 0.042, 0.011, 0.008, 0.0, 0.6),
            ( 0.10, 0.38 * s, 0.134, 0.034, 0.009, 0.006, 0.0, 0.6),
            ( 0.82, 0.22 * s, 0.078, 0.018, 0.006, 0.005, 0.0, 0.6),
        ], m_cream, smooth=False)
        b.add_box(Vector((0.28, 0.22 * s, 0.068)), Vector((0.36, 0.008, 0.010)), m_cyan)

    b.add_strut(Vector((-0.42, 0.38, 0.075)), Vector((-0.14, 0.14, 0.078)), 0.034, 0.016, m_carb, mirror=True)
    b.add_strut(Vector((-0.72, 0.30, 0.082)), Vector((-0.68, 0.10, 0.082)), 0.042, 0.018, m_metal, mirror=True)
    b.add_box(Vector((-0.78, 0.0, 0.152)), Vector((0.065, 0.56, 0.012)), m_cream)
    b.add_radiator_bay(-0.76, -0.34, 0.152, 0.11, 5, m_carb, m_metal)
    b.add_airbrakes(-0.82, -0.54, 0.38, 0.156, 0.09, m_carb_m, mirror=True)
    b.add_bargeboards(-0.18, 0.24, 0.16, 0.056, 0.042, m_carb)
    b.add_ag_pads(0.56, -0.50, 0.36, 0.030)
    b.add_nav_strobes(-0.46, 0.555, 0.092)
    b.add_stealth_nozzle(-1.12, -0.58, 0.34, 0.088, 0.094, 0.066, m_main, m_carb, m_plasma,
                         mirror=True, hex_style=True)
    b.add_diffuser_fins(-0.84, 0.12, 0.046, 0.040, 3, m_metal)
    return b


def build_ship_3_qwen() -> PartBuilder:
    """QWEN — Slate Indigo, Brushed Titanium & Charcoal Carbon ultra-long supersonic dart needle."""
    b = PartBuilder("ship_3_qwen")
    m_main = b.mat(0x3F4F92, gloss=12)      # Crisp metallic slate indigo
    m_ti = b.mat(0xA6B2C2, gloss=13)        # Bright brushed titanium upper carapace & pylons
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    b.loft_chined_hull([
        (-0.96, 0.0, 0.078, 0.092, 0.068, 0.040, 0.00, 0.46),
        (-0.36, 0.0, 0.088, 0.152, 0.082, 0.046, 0.01, 0.44),
        ( 0.24, 0.0, 0.080, 0.145, 0.072, 0.044, 0.00, 0.42),
        ( 0.76, 0.0, 0.060, 0.082, 0.044, 0.032, 0.00, 0.38),
        ( 1.28, 0.0, 0.034, 0.009, 0.008, 0.008, 0.00, 0.50),
    ], m_main, smooth=False)
    b.loft_chined_hull([
        (-0.92, 0.0, 0.040, 0.080, 0.018, 0.016, 0.0, 0.6),
        ( 0.20, 0.0, 0.042, 0.120, 0.020, 0.018, 0.0, 0.6),
        ( 1.06, 0.0, 0.030, 0.022, 0.010, 0.010, 0.0, 0.6),
    ], m_carb, smooth=False)
    b.add_stripe([
        (-0.76, 0.052, 0.154, 0.010),
        ( 0.26, 0.062, 0.148, 0.010),
        ( 1.08, 0.016, 0.060, 0.006),
    ], m_ti)

    b.add_flush_canopy(-0.26, 0.44, 0.130, 0.068, 0.078, m_glass, m_carb, m_carb_m)

    b.add_airfoil_wing(-0.56, 0.16, -0.74, -0.26, 0.13, 0.36, 0.074, 0.066, 0.028, 0.010, m_ti, mirror=True)
    b.add_strut(Vector((-0.66, 0.08, 0.080)), Vector((-0.78, 0.38, 0.095)), 0.040, 0.018, m_ti, mirror=True)
    b.add_strut(Vector((-0.34, 0.12, 0.078)), Vector((-0.62, 0.38, 0.095)), 0.032, 0.016, m_carb_m, mirror=True)

    for s in (-1.0, 1.0):
        b.loft_chined_hull([
            (-0.88, 0.40 * s, 0.095, 0.105, 0.076, 0.056, 0.00, 0.56),
            (-0.52, 0.40 * s, 0.095, 0.100, 0.074, 0.054, 0.00, 0.54),
            (-0.24, 0.40 * s, 0.088, 0.024, 0.022, 0.020, 0.00, 0.50),
        ], m_main, smooth=False)
        b.add_box(Vector((-0.56, 0.40 * s, 0.172)), Vector((0.40, 0.064, 0.010)), m_ti)
        b.add_box(Vector((-0.48, 0.495 * s, 0.095)), Vector((0.26, 0.008, 0.010)), m_cyan)

    b.add_radiator_bay(-0.86, -0.40, 0.152, 0.082, 5, m_carb, m_ti)
    b.add_airbrakes(-0.84, -0.56, 0.40, 0.172, 0.085, m_carb_m, mirror=True)
    b.add_bargeboards(0.04, 0.42, 0.145, 0.056, 0.042, m_carb)
    b.add_ag_pads(0.68, -0.56, 0.40, 0.032)
    b.add_nose_pitot(1.28, 0.034)
    b.add_nav_strobes(-0.52, 0.51, 0.098)

    b.add_stealth_nozzle(-1.12, -0.72, 0.40, 0.095, 0.092, 0.066, m_carb_m, m_carb, m_plasma,
                         mirror=True, hex_style=True)
    b.add_diffuser_fins(-0.96, 0.07, 0.044, 0.040, 5, m_ti)
    return b


def build_ship_4_glm() -> PartBuilder:
    """GLM — Matte Steel Blue, Off-White Aerospace Ceramic & Raw Carbon delta interceptor."""
    b = PartBuilder("ship_4_glm")
    m_main = b.mat(0x365578, gloss=11)
    m_white = b.mat(0xD2DAE2, gloss=10)
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_metal = b.mat(*MAT_GUNMETAL)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    b.loft_chined_hull([
        (-0.98, 0.0, 0.072, 0.24, 0.068, 0.038, 0.00, 0.62),
        (-0.34, 0.0, 0.088, 0.28, 0.084, 0.044, 0.01, 0.54),
        ( 0.28, 0.0, 0.080, 0.21, 0.068, 0.038, 0.00, 0.46),
        ( 0.80, 0.0, 0.058, 0.11, 0.040, 0.028, 0.00, 0.40),
        ( 1.22, 0.0, 0.036, 0.012, 0.010, 0.010, 0.00, 0.50),
    ], m_carb_m, smooth=False)

    b.loft_chined_hull([
        ( 0.10, 0.0, 0.095, 0.18, 0.056, 0.018, 0.00, 0.46),
        ( 0.66, 0.0, 0.072, 0.10, 0.034, 0.014, 0.00, 0.42),
        ( 1.20, 0.0, 0.038, 0.010, 0.008, 0.008, 0.00, 0.50),
    ], m_main, smooth=False)

    b.add_airfoil_wing(-0.88, 0.44, -1.00, -0.44, 0.18, 0.62, 0.074, 0.058, 0.044, 0.014, m_main,
                       mirror=True, winglet_h=0.125, winglet_mat=m_white, endplate_style=True)
    b.add_airfoil_wing(-0.74, 0.30, -0.88, -0.28, 0.22, 0.52, 0.102, 0.080, 0.024, 0.012, m_white, mirror=True)
    b.add_intake_duct(-0.26, 0.18, 0.27, 0.084, 0.050, 0.034, m_carb, mirror=True)
    b.add_radiator_bay(-0.86, -0.34, 0.146, 0.18, 7, m_carb, m_metal)
    b.add_airbrakes(-0.82, -0.52, 0.38, 0.106, 0.11, m_carb, mirror=True)
    b.add_bargeboards(0.24, 0.62, 0.21, 0.056, 0.044, m_carb)
    b.add_ag_pads(0.64, -0.52, 0.28, 0.026)
    b.add_nose_pitot(1.22, 0.036)
    b.add_nav_strobes(-0.76, 0.635, 0.068)

    b.add_airfoil_wing(-0.90, -0.46, -0.98, -0.74, 0.0, 0.0, 0.148, 0.235, 0.016, 0.007, m_white, mirror=False)
    b.add_flush_canopy(-0.24, 0.46, 0.130, 0.068, 0.086, m_glass, m_carb, m_carb_m)

    for s in (-1.0, 1.0):
        b.add_box(Vector((-0.34, 0.42 * s, 0.104)), Vector((0.36, 0.010, 0.008)), m_cyan)

    b.add_stealth_nozzle(-1.12, -0.56, 0.185, 0.076, 0.098, 0.058, m_carb_m, m_carb, m_plasma,
                         mirror=True, hex_style=False)
    b.add_diffuser_fins(-1.04, 0.24, 0.036, 0.040, 5, m_carb)
    return b


def build_ship_5_gemini() -> PartBuilder:
    """GEMINI — Cool Aerospace Ceramic White, Muted Motorsport Cobalt & Exposed Dark Titanium catamaran."""
    b = PartBuilder("ship_5_gemini")
    m_white = b.mat(0xD4DCE4, gloss=11)
    m_blue = b.mat(0x21489C, gloss=12)
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_metal = b.mat(*MAT_GUNMETAL)
    m_ti = b.mat(*MAT_TITANIUM)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    for s in (-1.0, 1.0):
        b.loft_chined_hull([
            (-0.92, 0.30 * s, 0.082, 0.120, 0.076, 0.048, 0.01, 0.56),
            (-0.28, 0.32 * s, 0.084, 0.128, 0.078, 0.048, 0.01, 0.54),
            ( 0.30, 0.29 * s, 0.074, 0.102, 0.064, 0.042, 0.00, 0.50),
            ( 0.82, 0.26 * s, 0.056, 0.068, 0.042, 0.030, 0.00, 0.46),
            ( 1.22, 0.23 * s, 0.038, 0.020, 0.014, 0.014, 0.00, 0.55),
        ], m_white, smooth=False)
        b.loft_chined_hull([
            (-0.88, 0.30 * s, 0.042, 0.105, 0.020, 0.020, 0.0, 0.65),
            ( 0.30, 0.29 * s, 0.040, 0.088, 0.018, 0.018, 0.0, 0.65),
            ( 1.12, 0.24 * s, 0.030, 0.026, 0.010, 0.010, 0.0, 0.65),
        ], m_carb, smooth=False)
        b.loft_chined_hull([
            (-0.86, 0.35 * s, 0.106, 0.075, 0.044, 0.034, 0.0, 0.55),
            (-0.36, 0.38 * s, 0.108, 0.072, 0.042, 0.032, 0.0, 0.55),
            ( 0.18, 0.34 * s, 0.098, 0.056, 0.034, 0.026, 0.0, 0.55),
            ( 0.72, 0.28 * s, 0.074, 0.034, 0.022, 0.018, 0.0, 0.55),
        ], m_blue, smooth=False)
        b.add_box(Vector((0.46, 0.185 * s, 0.064)), Vector((0.52, 0.008, 0.010)), m_cyan)

    b.add_airfoil_wing(-0.88, -0.44, -1.00, -0.68, 0.38, 0.58, 0.086, 0.078, 0.028, 0.010, m_blue,
                       mirror=True, winglet_h=0.065, winglet_mat=m_white, endplate_style=True)

    b.loft_chined_hull([
        (-0.86, 0.0, 0.082, 0.20, 0.068, 0.040, 0.0, 0.62),
        (-0.24, 0.0, 0.088, 0.19, 0.078, 0.044, 0.0, 0.58),
        ( 0.24, 0.0, 0.078, 0.13, 0.062, 0.038, 0.0, 0.50),
        ( 0.52, 0.0, 0.056, 0.022, 0.020, 0.020, 0.0, 0.50),
    ], m_carb_m, smooth=False)
    b.add_radiator_bay(-0.84, -0.32, 0.152, 0.17, 7, m_metal, m_ti)
    b.add_airbrakes(-0.82, -0.52, 0.34, 0.156, 0.095, m_carb_m, mirror=True)
    b.add_intake_duct(-0.18, 0.16, 0.32, 0.082, 0.052, 0.030, m_carb, mirror=True)
    b.add_bargeboards(0.08, 0.44, 0.185, 0.054, 0.042, m_carb)
    b.add_ag_pads(0.68, -0.52, 0.30, 0.024)
    b.add_nav_strobes(-0.84, 0.59, 0.082)
    b.add_flush_canopy(-0.26, 0.34, 0.132, 0.068, 0.088, m_glass, m_carb, m_carb_m)

    b.add_stealth_nozzle(-1.12, -0.58, 0.22, 0.080, 0.102, 0.058, m_carb_m, m_carb, m_plasma,
                         mirror=True, hex_style=False)
    b.add_diffuser_fins(-1.02, 0.10, 0.040, 0.042, 5, m_carb)
    return b


def build_ship_6_deepseek() -> PartBuilder:
    """DEEPSEEK — Stealth Steel-Navy, Brushed Gunmetal Titanium & Charcoal Carbon endurance hyper-craft."""
    b = PartBuilder("ship_6_deepseek")
    m_main = b.mat(0x2E4466, gloss=11)      # Readable stealth steel-navy
    m_ti = b.mat(0x8E9CAC, gloss=13)        # Contrasting brushed gunmetal-silver armor plates
    m_metal = b.mat(*MAT_GUNMETAL)
    m_carb = b.mat(*MAT_CARBON)
    m_carb_m = b.mat(*MAT_CARBON_MID)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    b.loft_chined_hull([
        (-0.96, 0.0, 0.088, 0.22, 0.082, 0.048, 0.01, 0.58),
        (-0.34, 0.0, 0.096, 0.26, 0.094, 0.052, 0.01, 0.54),
        ( 0.28, 0.0, 0.088, 0.24, 0.082, 0.048, 0.01, 0.50),
        ( 0.80, 0.0, 0.066, 0.14, 0.050, 0.036, 0.00, 0.44),
        ( 1.22, 0.0, 0.042, 0.022, 0.014, 0.014, 0.00, 0.55),
    ], m_main, smooth=False)
    # Brushed titanium nose ridge so the heavy endurance snout reads crisply
    b.add_stripe([
        ( 0.42, 0.090, 0.158, 0.010),
        ( 0.86, 0.056, 0.112, 0.008),
        ( 1.18, 0.016, 0.058, 0.005),
    ], m_ti)

    for s in (-1.0, 1.0):
        b.loft_chined_hull([
            (-0.92, 0.30 * s, 0.088, 0.135, 0.076, 0.048, 0.01, 0.60),
            (-0.26, 0.34 * s, 0.088, 0.140, 0.074, 0.048, 0.01, 0.58),
            ( 0.36, 0.28 * s, 0.074, 0.110, 0.058, 0.040, 0.00, 0.54),
            ( 0.84, 0.21 * s, 0.056, 0.068, 0.038, 0.030, 0.00, 0.50),
        ], m_main, smooth=False)
        b.loft_chined_hull([
            (-0.82, 0.34 * s, 0.156, 0.084, 0.016, 0.012, 0.0, 0.62),
            (-0.18, 0.38 * s, 0.154, 0.086, 0.016, 0.012, 0.0, 0.62),
            ( 0.46, 0.30 * s, 0.126, 0.062, 0.014, 0.010, 0.0, 0.62),
            ( 0.82, 0.22 * s, 0.092, 0.032, 0.010, 0.008, 0.0, 0.62),
        ], m_ti, smooth=False)
        b.add_box(Vector((0.20, 0.425 * s, 0.082)), Vector((0.36, 0.008, 0.008)), m_cyan)

    b.add_intake_duct(0.42, 0.78, 0.22, 0.066, 0.058, 0.034, m_carb_m, mirror=True)
    b.add_airfoil_wing(-0.88, -0.18, -0.98, -0.58, 0.38, 0.56, 0.082, 0.066, 0.034, 0.012, m_ti, mirror=True)
    b.add_radiator_bay(-0.86, -0.28, 0.172, 0.17, 8, m_carb, m_ti)
    b.add_airbrakes(-0.82, -0.50, 0.34, 0.166, 0.105, m_carb_m, mirror=True)
    b.add_bargeboards(0.02, 0.38, 0.45, 0.058, 0.046, m_carb)
    b.add_ag_pads(0.72, -0.54, 0.32, 0.028)
    b.add_nose_pitot(1.22, 0.042)
    b.add_nav_strobes(-0.78, 0.57, 0.072)
    b.add_flush_canopy(-0.24, 0.44, 0.144, 0.068, 0.090, m_glass, m_carb, m_metal)

    b.add_stealth_nozzle(-1.14, -0.52, 0.24, 0.088, 0.116, 0.068, m_carb_m, m_carb, m_plasma,
                         mirror=True, hex_style=False)
    b.add_diffuser_fins(-1.04, 0.10, 0.042, 0.048, 5, m_ti)
    return b


def build_ship_7_grok() -> PartBuilder:
    """GROK — Brutalist Stealth Interceptor in Matte Obsidian & Raw Brushed Titanium."""
    b = PartBuilder("ship_7_grok")
    m_obs = b.mat(0x1E232C, gloss=9)
    m_ti = b.mat(0x9AA5B4, gloss=13)        # High-contrast raw brushed titanium stealth facets
    m_steel = b.mat(0x464F5E, gloss=11)
    m_carb = b.mat(*MAT_CARBON)
    m_glass = b.mat(*MAT_GLASS)
    m_plasma = b.mat(*MAT_GLOW_PLASMA)
    m_white = b.mat(*MAT_GLOW_WHITE)

    b.loft_chined_hull([
        (-0.86, 0.0, 0.086, 0.17, 0.074, 0.042, 0.01, 0.42),
        (-0.26, 0.0, 0.096, 0.22, 0.086, 0.046, 0.01, 0.38),
        ( 0.28, 0.0, 0.086, 0.18, 0.070, 0.042, 0.00, 0.36),
        ( 0.78, 0.0, 0.062, 0.095, 0.040, 0.030, 0.00, 0.32),
        ( 1.24, 0.0, 0.034, 0.008, 0.008, 0.008, 0.00, 0.50),
    ], m_obs, smooth=False)

    b.add_stripe([
        (-0.68, 0.065, 0.160, 0.009),
        (-0.18, 0.078, 0.174, 0.010),
        ( 0.34, 0.064, 0.148, 0.009),
        ( 0.94, 0.020, 0.072, 0.006),
    ], m_ti)

    b.add_flush_canopy(-0.24, 0.44, 0.138, 0.068, 0.084, m_glass, m_carb, m_steel)

    b.add_airfoil_wing(-0.78, -0.14, -0.96, -0.44, 0.16, 0.62, 0.092, 0.072, 0.040, 0.014, m_steel, mirror=True)
    b.add_airfoil_wing(-0.68, -0.18, -0.84, -0.42, 0.18, 0.54, 0.110, 0.090, 0.018, 0.010, m_ti, mirror=True)

    for s in (-1.0, 1.0):
        b.loft_chined_hull([
            (-0.92, 0.60 * s, 0.078, 0.054, 0.028, 0.020, 0.0, 0.45),
            (-0.34, 0.50 * s, 0.074, 0.052, 0.026, 0.018, 0.0, 0.45),
            ( 0.24, 0.38 * s, 0.062, 0.036, 0.020, 0.014, 0.0, 0.45),
            ( 0.72, 0.28 * s, 0.046, 0.018, 0.012, 0.010, 0.0, 0.45),
            ( 1.02, 0.22 * s, 0.034, 0.007, 0.007, 0.007, 0.0, 0.50),
        ], m_obs, smooth=False)
        b.loft_chined_hull([
            (-0.76, 0.58 * s, 0.104, 0.022, 0.007, 0.005, 0.0, 0.5),
            ( 0.12, 0.40 * s, 0.082, 0.016, 0.006, 0.004, 0.0, 0.5),
            ( 0.84, 0.26 * s, 0.052, 0.007, 0.004, 0.003, 0.0, 0.5),
        ], m_ti, smooth=False)
        b.add_box(Vector((-0.24, 0.50 * s, 0.078)), Vector((0.40, 0.007, 0.008)), m_white)

    b.add_airfoil_wing(-0.92, -0.46, -1.04, -0.70, 0.26, 0.38, 0.090, 0.012, 0.020, 0.008, m_steel, mirror=True)
    b.add_strut(Vector((-0.34, 0.15, 0.080)), Vector((-0.26, 0.48, 0.074)), 0.026, 0.014, m_carb, mirror=True)
    b.add_radiator_bay(-0.82, -0.34, 0.164, 0.11, 6, m_carb, m_ti)
    b.add_airbrakes(-0.80, -0.52, 0.36, 0.108, 0.095, m_ti, mirror=True)
    b.add_intake_duct(-0.24, 0.12, 0.20, 0.076, 0.042, 0.028, m_steel, mirror=True)
    b.add_ag_pads(0.68, -0.48, 0.34, 0.028)
    b.add_nose_pitot(1.24, 0.034)
    b.add_nav_strobes(-0.62, 0.63, 0.078)
    b.add_stealth_nozzle(-1.08, -0.58, 0.165, 0.080, 0.088, 0.056, m_steel, m_carb, m_plasma,
                         mirror=True, hex_style=False)
    b.add_diffuser_fins(-1.00, 0.08, 0.042, 0.038, 5, m_ti)
    return b


SHIP_BUILDERS = [
    build_ship_0_opus,
    build_ship_1_astra,
    build_ship_2_inkling,
    build_ship_3_qwen,
    build_ship_4_glm,
    build_ship_5_gemini,
    build_ship_6_deepseek,
    build_ship_7_grok,
]

# Distinct Wipeout HD Fury motorsport liveries baked into each craft's 512x512 RGBA texture
SHIP_LIVERIES = [
    {"num": "01", "stripe_hex": 0xE8D8BE, "accent_hex": 0x20252E, "num_hex": 0xF5EFE4, "style": "chevron",     "seed": 11, "num_top_uv": (0.76, 0.75), "num_wing_uv": (0.31, 0.135)},
    {"num": "02", "stripe_hex": 0xDDE5EE, "accent_hex": 0x48E8A8, "num_hex": 0xF2F7FA, "style": "twin_stripe", "seed": 22, "num_top_uv": (0.74, 0.75), "num_wing_uv": (0.38, 0.145)},
    {"num": "03", "stripe_hex": 0xEFECE4, "accent_hex": 0x42E4F5, "num_hex": 0xF6F4EE, "style": "slash",       "seed": 33, "num_top_uv": (0.64, 0.75), "num_wing_uv": (0.42, 0.145)},
    {"num": "04", "stripe_hex": 0xD2DCE8, "accent_hex": 0x4CE6F5, "num_hex": 0xF4F8FC, "style": "twin_stripe", "seed": 44, "num_top_uv": (0.72, 0.75), "num_wing_uv": (0.28, 0.145)},
    {"num": "05", "stripe_hex": 0xE6EEF5, "accent_hex": 0x3FD8F2, "num_hex": 0x162230, "style": "chevron",     "seed": 55, "num_top_uv": (0.74, 0.75), "num_wing_uv": (0.32, 0.155)},
    {"num": "06", "stripe_hex": 0x1F4DA8, "accent_hex": 0x42DCFA, "num_hex": 0x182640, "style": "twin_stripe", "seed": 66, "num_top_uv": (0.58, 0.75), "num_wing_uv": (0.62, 0.115)},
    {"num": "07", "stripe_hex": 0xB8C6D6, "accent_hex": 0x48E0FA, "num_hex": 0xF2F6FA, "style": "stealth",     "seed": 77, "num_top_uv": (0.76, 0.75), "num_wing_uv": (0.40, 0.125)},
    {"num": "08", "stripe_hex": 0xB8C2CE, "accent_hex": 0xF2F6FA, "num_hex": 0xF4F7FA, "style": "stealth",     "seed": 88, "num_top_uv": (0.74, 0.75), "num_wing_uv": (0.30, 0.145)},
]


def main():
    out_dir = sys.argv[-1] if len(sys.argv) > 1 and not sys.argv[-1].endswith(".py") else "/tmp/slipstream_blender"
    tex_dir = os.path.join(out_dir, "ship_tex")
    render_dir = "/Users/basiclines/.copilot/session-state/22b47ad2-8569-4007-a4dd-2d852bdf85e1/files/blender-renders"
    os.makedirs(out_dir, exist_ok=True)
    os.makedirs(tex_dir, exist_ok=True)
    os.makedirs(render_dir, exist_ok=True)

    clear_scene()
    setup_studio(1440, 840)

    exported = []
    objs = []
    for i, (fn, livery) in enumerate(zip(SHIP_BUILDERS, SHIP_LIVERIES)):
        builder = fn()
        tex_path = os.path.join(tex_dir, f"{builder.name}.png")
        obj, data = builder.finalize(bake_ao=True, ao_rays=24, livery=livery, tex_out_path=tex_path)
        col = i % 4
        row = i // 4
        obj.location = Vector(((col - 1.5) * 2.85, (0.5 - row) * 2.25, 0.0))
        obj.rotation_euler = (0.0, 0.0, math.radians(-28.0))
        objs.append(obj)
        exported.append(data)
        print(f"  {data['name']}: {len(data['verts'])} verts, {len(data['indices'])//3} tris")

    # 1. Front 3/4 Fleet Contact Sheet
    add_camera_aimed((0.0, -12.6, 6.8), (0.0, 0.0, 0.08), lens=38.0)
    render_to(os.path.join(render_dir, "hq_ships_front.png"))

    # 2. Rear 3/4 Chase View Contact Sheet (primary gameplay angle!)
    for obj in objs:
        obj.rotation_euler = (0.0, 0.0, math.radians(150.0))
    add_camera_aimed((0.0, -12.6, 5.6), (0.0, 0.0, 0.08), lens=38.0)
    render_to(os.path.join(render_dir, "hq_ships_rear.png"))

    # 3. Hero close-up of Opus (#0), Astra (#1), Gemini (#5), and Grok (#7) — cleanly framed!
    for i, obj in enumerate(objs):
        obj.hide_render = i not in (0, 1, 5, 7)
    objs[0].location = Vector((-1.45, 0.62, 0.0))
    objs[0].rotation_euler = (0.0, 0.0, math.radians(-30.0))
    objs[1].location = Vector(( 1.45, 0.62, 0.0))
    objs[1].rotation_euler = (0.0, 0.0, math.radians(-26.0))
    objs[5].location = Vector((-1.42, -0.78, 0.0))
    objs[5].rotation_euler = (0.0, 0.0, math.radians(150.0))
    objs[7].location = Vector(( 1.42, -0.78, 0.0))
    objs[7].rotation_euler = (0.0, 0.0, math.radians(-34.0))
    add_camera_aimed((0.0, -6.4, 2.75), (0.0, -0.05, 0.08), lens=38.0)
    render_to(os.path.join(render_dir, "hq_ships_hero.png"))

    with open(os.path.join(out_dir, "ships.json"), "w") as f:
        json.dump(exported, f)
    print("Saved HQ textured ships.json, 8 PNG liveries, and 3 studio renders.")


if __name__ == "__main__":
    main()
