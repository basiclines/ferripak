"""Models Wipeout track architecture, weapons, pickups, and biome hero landmarks in Blender 5.2+,
renders studio inspection contact sheets, and saves intermediate mesh data."""

import json
import math
import os
import sys
import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(__file__))
from common import (
    PartBuilder, MAT_GLASS, MAT_CHROME, MAT_GUNMETAL, MAT_DARK_RECESS, MAT_BRONZE,
    MAT_GLOW_CYAN, MAT_GLOW_AMBER, MAT_GLOW_RED, MAT_GLOW_WHITE, clear_scene, setup_studio,
    add_camera_aimed, render_to,
)


def build_gantry_arch() -> PartBuilder:
    """Swept futuristic Wipeout Start/Finish truss gantry spanning Y in [-1.08, +1.08], height 1.12."""
    b = PartBuilder("gantry_arch")
    m_carb = b.mat(0x1E2530, gloss=7)
    m_steel = b.mat(0x465566, gloss=11)
    m_light = b.mat(0xDCE6EE, gloss=12)
    m_dark = b.mat(*MAT_DARK_RECESS)
    m_cyan = b.mat(*MAT_GLOW_CYAN)
    m_amber = b.mat(*MAT_GLOW_AMBER)
    m_red = b.mat(*MAT_GLOW_RED)

    for s in (-1.0, 1.0):
        # Armored cantilevered pylons leaning dynamically forward over the grid
        b.loft_chined_hull([
            (-0.20, 1.12 * s, 0.00, 0.16, 0.14, 0.01, 0.0, 0.65),
            (-0.12, 1.06 * s, 0.50, 0.12, 0.11, 0.09, 0.0, 0.65),
            ( 0.02, 0.98 * s, 0.98, 0.10, 0.10, 0.08, 0.0, 0.65),
        ], m_carb, smooth=False)
        # Brushed ceramic outer fairing & recessed vertical telemetry strip
        b.add_box(Vector((-0.04, 1.18 * s, 0.48)), Vector((0.20, 0.055, 0.92)), m_light, rot_euler=(0, math.radians(-8), 0))
        b.add_box(Vector((0.06, 0.99 * s, 0.50)), Vector((0.025, 0.025, 0.78)), m_cyan, rot_euler=(0, math.radians(-8), 0))
        b.add_box(Vector((-0.14, 0.99 * s, 0.50)), Vector((0.025, 0.025, 0.78)), m_cyan, rot_euler=(0, math.radians(-8), 0))
        # Structural diagonal truss gussets & dual comms spires
        b.add_strut(Vector((0.0, 1.00, 0.60)), Vector((0.02, 0.62, 0.95)), 0.036, 0.036, m_steel, mirror=False)
        b.add_strut(Vector((0.0, 1.00 * s, 0.60)), Vector((0.02, 0.62 * s, 0.95)), 0.036, 0.036, m_steel, mirror=False)
        b.add_cylinder(Vector((0.04, 1.08 * s, 1.24)), 0.022, 0.008, 0.34, 8, m_steel, smooth=False)
        b.add_cylinder(Vector((0.04, 1.08 * s, 1.42)), 0.018, 0.018, 0.03, 8, m_red, smooth=False)

    # Sculpted twin-beam overhead bridge truss + aerodynamic top cowl
    b.add_box(Vector((0.02, 0.0, 0.99)), Vector((0.30, 2.28, 0.16)), m_carb)
    b.add_box(Vector((0.02, 0.0, 1.10)), Vector((0.22, 2.22, 0.055)), m_light)
    b.add_box(Vector((0.02, 0.0, 0.94)), Vector((0.35, 1.46, 0.14)), m_dark)
    # Recessed start-light hood visor
    b.add_box(Vector((0.22, 0.0, 1.01)), Vector((0.08, 1.48, 0.025)), m_steel)
    b.add_box(Vector((-0.18, 0.0, 1.01)), Vector((0.08, 1.48, 0.025)), m_steel)

    b.add_box(Vector((0.18, 0.0, 1.06)), Vector((0.024, 2.12, 0.022)), m_cyan)
    b.add_box(Vector((-0.14, 0.0, 1.06)), Vector((0.024, 2.12, 0.022)), m_cyan)
    b.add_box(Vector((0.02, 0.0, 0.85)), Vector((0.06, 1.80, 0.022)), m_cyan)

    # Five motorsport F1/Wipeout starting light pods across the bridge
    for k in range(5):
        y = (k - 2.0) * 0.24
        b.add_box(Vector((0.20, y, 0.94)), Vector((0.025, 0.14, 0.065)), m_amber)
        b.add_box(Vector((-0.16, y, 0.94)), Vector((0.025, 0.14, 0.065)), m_amber)
    return b


def build_chevron_pylon() -> PartBuilder:
    """Angled holographic corner-warning chevron board mounted on a metallic mast."""
    b = PartBuilder("chevron_pylon")
    m_steel = b.mat(*MAT_GUNMETAL)
    m_light = b.mat(0xD8E4EE, gloss=10)
    m_cyan = b.mat(*MAT_GLOW_CYAN)
    m_amber = b.mat(*MAT_GLOW_AMBER)

    b.add_cylinder(Vector((0.0, 0.0, 0.12)), 0.16, 0.12, 0.24, 8, m_steel, smooth=False)
    b.add_box(Vector((0.0, 0.0, 0.65)), Vector((0.10, 0.10, 1.0)), m_steel)
    # Angled signboard backing
    b.add_box(Vector((0.0, 0.0, 1.05)), Vector((0.14, 0.68, 0.42)), m_steel)
    b.add_box(Vector((0.0, 0.0, 1.28)), Vector((0.10, 0.72, 0.05)), m_light)
    # Glowing chevron accent bars on front & back
    for sx in (-1.0, 1.0):
        b.add_box(Vector((0.08 * sx, 0.0, 1.13)), Vector((0.02, 0.56, 0.06)), m_amber)
        b.add_box(Vector((0.08 * sx, 0.0, 0.97)), Vector((0.02, 0.56, 0.06)), m_cyan)
    return b


def build_pickup_pad() -> PartBuilder:
    """Hexagonal beveled weapon-pad base embedded on the track."""
    b = PartBuilder("pickup_pad")
    m_dark = b.mat(0x182636, gloss=9)
    m_cyan = b.mat(*MAT_GLOW_CYAN)
    b.add_cylinder(Vector((0.0, 0.0, 0.03)), 0.50, 0.44, 0.06, 6, m_dark, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.065)), 0.36, 0.36, 0.02, 6, m_cyan, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.075)), 0.26, 0.26, 0.02, 6, m_dark, smooth=False)
    return b


def build_pickup_crystal() -> PartBuilder:
    """Floating faceted crystalline octahedron weapon core with glowing inner band."""
    b = PartBuilder("pickup_crystal")
    m_cyan = b.mat(0x4EEEF8, gloss=15, emit=10)
    m_core = b.mat(*MAT_GLOW_WHITE)
    m_frame = b.mat(*MAT_CHROME)

    # Faceted double pyramid crystal
    b.add_cylinder(Vector((0.0, 0.0, 0.22)), 0.30, 0.01, 0.44, 6, m_cyan, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, -0.22)), 0.01, 0.30, 0.44, 6, m_cyan, smooth=False)
    # Equatorial chrome frame + white glowing core ring
    b.add_cylinder(Vector((0.0, 0.0, 0.0)), 0.34, 0.34, 0.07, 6, m_frame, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.0)), 0.36, 0.36, 0.03, 6, m_core, smooth=False)
    return b


def build_weapon_seeker() -> PartBuilder:
    """3D Wipeout homing Seeker missile with warhead, cruciform tail fins and hot nozzle."""
    b = PartBuilder("weapon_seeker")
    m_body = b.mat(0xF0F4F8, gloss=12)
    m_red = b.mat(0xF04432, gloss=12)
    m_metal = b.mat(*MAT_GUNMETAL)
    m_glow = b.mat(*MAT_GLOW_AMBER)

    # Missile fuselage oriented along +X
    b.add_cylinder(Vector((0.0, 0.0, 0.0)), 0.14, 0.14, 0.86, 10, m_body, rot_euler=(0, math.pi / 2, 0))
    b.add_cylinder(Vector((0.60, 0.0, 0.0)), 0.14, 0.015, 0.38, 10, m_red, rot_euler=(0, math.pi / 2, 0))
    b.add_cylinder(Vector((-0.48, 0.0, 0.0)), 0.11, 0.14, 0.12, 10, m_metal, rot_euler=(0, math.pi / 2, 0))
    b.add_cylinder(Vector((-0.55, 0.0, 0.0)), 0.08, 0.09, 0.04, 10, m_glow, rot_euler=(0, math.pi / 2, 0))
    # Cruciform swept tail fins
    b.add_box(Vector((-0.34, 0.0, 0.0)), Vector((0.28, 0.56, 0.035)), m_red)
    b.add_box(Vector((-0.34, 0.0, 0.0)), Vector((0.28, 0.035, 0.56)), m_red)
    return b


def build_weapon_mine() -> PartBuilder:
    """Armored spiky proximity mine with pulsing red/amber core dome."""
    b = PartBuilder("weapon_mine")
    m_dark = b.mat(0x28242B, gloss=9)
    m_chrome = b.mat(*MAT_CHROME)
    m_red = b.mat(*MAT_GLOW_RED)
    m_amber = b.mat(*MAT_GLOW_AMBER)

    b.add_cylinder(Vector((0.0, 0.0, 0.10)), 0.42, 0.34, 0.18, 8, m_dark, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.22)), 0.22, 0.14, 0.10, 8, m_red, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.08)), 0.45, 0.45, 0.03, 8, m_amber, smooth=False)
    for k in range(6):
        a = k * math.tau / 6.0
        b.add_cylinder(
            Vector((math.cos(a) * 0.42, math.sin(a) * 0.42, 0.12)),
            0.06, 0.01, 0.20, 6, m_chrome,
            rot_euler=(0.0, math.pi / 2.2, a),
            smooth=False,
        )
    return b


def build_prop_turbine_tower() -> PartBuilder:
    """Sleek futuristic offshore wind turbine mast + maintenance ring + sculpted nacelle."""
    b = PartBuilder("prop_turbine_tower")
    m_white = b.mat(0xE2ECF0, gloss=11)
    m_steel = b.mat(0x465E6C, gloss=10)
    m_dark = b.mat(0x1E2A36, gloss=7)
    m_cyan = b.mat(*MAT_GLOW_CYAN)
    m_red = b.mat(*MAT_GLOW_RED)

    # Stepped offshore caisson base + catwalk collar
    b.add_cylinder(Vector((0.0, 0.0, 0.06)), 0.18, 0.15, 0.12, 14, m_steel, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.13)), 0.156, 0.156, 0.022, 14, m_cyan, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.155)), 0.14, 0.11, 0.03, 14, m_dark, smooth=False)
    # Smooth 12-sided tapered aerospace mast
    b.add_cylinder(Vector((0.0, 0.0, 0.51)), 0.10, 0.048, 0.72, 12, m_white, smooth=True)
    # Sculpted aerodynamic turbine nacelle head + aviation beacon
    b.loft_chined_hull([
        (-0.18, 0.0, 0.88, 0.078, 0.078, 0.062, 0.0, 0.6),
        ( 0.00, 0.0, 0.89, 0.090, 0.088, 0.072, 0.0, 0.6),
        ( 0.19, 0.0, 0.88, 0.064, 0.064, 0.056, 0.0, 0.6),
    ], m_white)
    b.add_box(Vector((-0.05, 0.0, 0.98)), Vector((0.035, 0.035, 0.032)), m_red)
    b.add_box(Vector((0.05, 0.0, 0.97)), Vector((0.06, 0.045, 0.02)), m_cyan)
    return b


def build_prop_turbine_rotor() -> PartBuilder:
    """Three-blade tapered airfoil wind-turbine rotor centered at origin (rotates around X)."""
    b = PartBuilder("prop_turbine_rotor")
    m_blade = b.mat(0xEAF4F4, gloss=11)
    m_tip = b.mat(0x2DC8C8, gloss=12, emit=6)
    m_hub = b.mat(0x3B4B58, gloss=10)

    b.add_cylinder(Vector((0.02, 0.0, 0.0)), 0.062, 0.022, 0.12, 10, m_hub, rot_euler=(0, math.pi / 2, 0))
    for k in range(3):
        a = k * math.tau / 3.0
        dy, dz = math.cos(a), math.sin(a)
        py, pz = -dz, dy
        rings = []
        for t, r, w, th in [(0.05, 0.06, 0.028, 0.018), (0.30, 0.30, 0.046, 0.016), (0.75, 0.74, 0.028, 0.010), (1.0, 0.96, 0.010, 0.005)]:
            cy, cz = dy * r, dz * r
            rings.append([
                Vector((th, cy + py * w, cz + pz * w)),
                Vector((th * 0.4, cy - py * w, cz - pz * w)),
                Vector((-th * 0.6, cy - py * w * 0.7, cz - pz * w * 0.7)),
                Vector((-th * 0.4, cy + py * w * 0.8, cz + pz * w * 0.8)),
            ])
        b.loft(rings[:3], m_blade, True, False, False)
        b.loft(rings[2:], m_tip, False, True, False)
    return b


def build_prop_sea_relay() -> PartBuilder:
    """Futuristic offshore communications relay tower with cantilevered radar dish & beacon."""
    b = PartBuilder("prop_sea_relay")
    m_steel = b.mat(0x6E8794, gloss=9)
    m_light = b.mat(0xC6DCE0, gloss=10)
    m_dark = b.mat(*MAT_GUNMETAL)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    # Stepped sea platform + central shaft + upper observation ring
    b.add_cylinder(Vector((0.0, 0.0, 0.08)), 0.62, 0.56, 0.16, 8, m_dark, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.40)), 0.28, 0.22, 0.54, 8, m_steel, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.68)), 0.48, 0.42, 0.14, 8, m_light, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.70)), 0.49, 0.49, 0.03, 8, m_cyan, smooth=False)
    # Angled comms mast & parabolic dish
    b.add_cylinder(Vector((0.0, 0.0, 0.92)), 0.05, 0.025, 0.36, 8, m_light)
    b.add_cylinder(Vector((0.26, 0.0, 0.96)), 0.24, 0.04, 0.10, 12, m_light, rot_euler=(0, math.radians(65), 0))
    b.add_cylinder(Vector((0.0, 0.0, 1.12)), 0.06, 0.06, 0.05, 8, m_cyan)
    return b


def build_prop_sea_stack() -> PartBuilder:
    """Multi-tiered sculpted coastal basalt sea cliff with shoreline surf collar and mossy plateau."""
    b = PartBuilder("prop_sea_stack")
    m_foam = b.mat(0x7DA8B4, gloss=5)
    m_rock_lo = b.mat(0x283D47, gloss=4)
    m_rock = b.mat(0x3B5660, gloss=4)
    m_rock_hi = b.mat(0x4E6C74, gloss=4)
    m_moss = b.mat(0x467A56, gloss=3)

    sides = 16
    levels = [
        (0.00, 1.06),
        (0.06, 0.96),
        (0.26, 0.84),
        (0.50, 0.68),
        (0.74, 0.50),
        (0.94, 0.36),
    ]
    rings = []
    for lv, (h, rad) in enumerate(levels):
        ring = []
        for i in range(sides):
            a = i * math.tau / sides
            # Smooth columnar basalt profile (consistent across heights so normals always slope outward/up!)
            col_shape = 0.86 + 0.16 * math.sin(a * 3.0 + 0.6) + 0.08 * math.cos(a * 5.0)
            strata = 1.0 + 0.03 * math.sin(lv * 2.1 + i * 0.7)
            r = rad * col_shape * strata
            ring.append(Vector((math.cos(a) * r, math.sin(a) * r, h)))
        rings.append(ring)
    b.loft(rings[0:2], m_foam, True, False, False)
    b.loft(rings[1:3], m_rock_lo, False, False, False)
    b.loft(rings[2:4], m_rock, False, False, False)
    b.loft(rings[3:6], m_rock_hi, False, False, False)
    cap_ring = [Vector((p.x * 0.86, p.y * 0.86, 1.0)) for p in rings[-1]]
    b.loft([rings[-1], cap_ring], m_moss, False, True, False)
    return b


def build_prop_desert_mesa() -> PartBuilder:
    """Stratified 16-sided canyon sandstone mesa with sculpted red-rock terraced ledges."""
    b = PartBuilder("prop_desert_mesa")
    m_base = b.mat(0x88422A, gloss=3)
    m_mid = b.mat(0xB86240, gloss=3)
    m_band = b.mat(0x9E5034, gloss=3)
    m_top = b.mat(0xD8865A, gloss=3)

    sides = 16
    levels = [(0.0, 1.02), (0.18, 0.94), (0.36, 0.76), (0.52, 0.84), (0.70, 0.74), (0.86, 0.70), (1.0, 0.62)]
    rings = []
    for lv, (h, rad) in enumerate(levels):
        ring = []
        for i in range(sides):
            a = i * math.tau / sides + lv * 0.06
            j = 0.82 + 0.24 * abs(math.cos(i * 2.9 + lv * 0.9))
            ring.append(Vector((math.cos(a) * rad * j, math.sin(a) * rad * j, h)))
        rings.append(ring)
    b.loft(rings[0:3], m_base, True, False, False)
    b.loft(rings[2:4], m_mid, False, False, False)
    b.loft(rings[3:6], m_band, False, False, False)
    b.loft(rings[5:7], m_top, False, True, False)
    return b


def build_prop_desert_spire() -> PartBuilder:
    """Wind-eroded desert hoodoo rock spire with narrow neck and overhanging sandstone cap."""
    b = PartBuilder("prop_desert_spire")
    m_low = b.mat(0x964C32, gloss=3)
    m_cap = b.mat(0xCA764C, gloss=4)

    sides = 10
    levels = [(0.0, 0.78), (0.20, 0.44), (0.64, 0.26), (0.76, 0.88), (0.92, 0.80), (1.0, 0.52)]
    rings = []
    for lv, (h, rad) in enumerate(levels):
        ring = []
        for i in range(sides):
            a = i * math.tau / sides
            j = 0.85 + 0.22 * abs(math.sin(i * 2.3 + lv * 1.1))
            ring.append(Vector((math.cos(a) * rad * j, math.sin(a) * rad * j, h)))
        rings.append(ring)
    b.loft(rings[0:4], m_low, True, False, False)
    b.loft(rings[3:6], m_cap, False, True, False)
    return b


def build_prop_solar_array() -> PartBuilder:
    """Industrial solar-collector mast with twin tilted metallic-blue photovoltaic wing banks."""
    b = PartBuilder("prop_solar_array")
    m_steel = b.mat(0x5A7284, gloss=10)
    m_frame = b.mat(0xBACDD8, gloss=11)
    m_cell = b.mat(0x1C4B8C, gloss=14)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    b.add_cylinder(Vector((0.0, 0.0, 0.36)), 0.12, 0.08, 0.72, 8, m_steel, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.76)), 0.16, 0.12, 0.12, 8, m_frame, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.85)), 0.07, 0.07, 0.05, 8, m_cyan)
    for s in (-1.0, 1.0):
        # Tilted solar wing backing frame + segmented glossy sapphire panels
        b.add_box(Vector((0.0, 0.58 * s, 0.68)), Vector((0.46, 0.78, 0.03)), m_frame, rot_euler=(0.0, math.radians(22), 0.0))
        for p in (-0.20, 0.20):
            b.add_box(Vector((0.02, (0.58 + p * 0.88) * s, 0.705)), Vector((0.38, 0.32, 0.02)), m_cell, rot_euler=(0.0, math.radians(22), 0.0))
    return b


def build_prop_habitat_ring() -> PartBuilder:
    """Iconic Wipeout orbital rotating torus space habitat with recessed cyan observation bands."""
    b = PartBuilder("prop_habitat_ring")
    m_hull = b.mat(0x526A88, gloss=11)
    m_trim = b.mat(0xC2D6E6, gloss=12)
    m_dark = b.mat(*MAT_DARK_RECESS)
    m_cyan = b.mat(*MAT_GLOW_CYAN)

    sides = 18
    r_out, r_in = 1.0, 0.78
    t = 0.13
    for i in range(sides):
        a0 = i * math.tau / sides
        a1 = (i + 1) * math.tau / sides
        def ring_at(a, ro, ri, th):
            ca, sa = math.cos(a), math.sin(a)
            return [
                Vector((-th, ca * ro, sa * ro)),
                Vector(( th, ca * ro, sa * ro)),
                Vector(( th * 0.78, ca * ri, sa * ri)),
                Vector((-th * 0.78, ca * ri, sa * ri)),
            ]
        mat = m_trim if (i % 2 == 0) else m_hull
        b.loft([ring_at(a0, r_out, r_in, t), ring_at(a1, r_out, r_in, t)], mat, False, False, False)
        # Sleek continuous inner glowing viewport band + recessed docking ribs
        if i % 2 == 0:
            b.loft([ring_at(a0, 0.91, 0.85, t + 0.014), ring_at(a1, 0.91, 0.85, t + 0.014)], m_cyan, False, False, False)
        else:
            b.loft([ring_at(a0, 0.91, 0.85, t + 0.010), ring_at(a1, 0.91, 0.85, t + 0.010)], m_dark, False, False, False)
    return b


def build_prop_habitat_core() -> PartBuilder:
    """Spinning 3-spoke docking core inside the orbital habitat ring."""
    b = PartBuilder("prop_habitat_core")
    m_trim = b.mat(0xA4C0D6, gloss=11)
    m_cyan = b.mat(*MAT_GLOW_CYAN)
    b.add_cylinder(Vector((0.0, 0.0, 0.0)), 0.16, 0.16, 0.34, 10, m_trim, rot_euler=(0, math.pi / 2, 0))
    b.add_cylinder(Vector((0.0, 0.0, 0.0)), 0.18, 0.18, 0.06, 10, m_cyan, rot_euler=(0, math.pi / 2, 0))
    for k in range(3):
        a = k * math.tau / 3.0
        b.add_box(
            Vector((0.0, math.cos(a) * 0.42, math.sin(a) * 0.42)),
            Vector((0.08, 0.80, 0.07)),
            m_trim,
            rot_euler=(a, 0.0, 0.0),
        )
    return b


def build_prop_asteroid() -> PartBuilder:
    """Faceted metallic/silicate orbital asteroid."""
    b = PartBuilder("prop_asteroid")
    m_rock = b.mat(0x646A82, gloss=5)
    m_ore = b.mat(0x8A94B0, gloss=9)

    sides = 10
    levels = [(-0.78, 0.12), (-0.42, 0.74), (0.05, 0.98), (0.48, 0.72), (0.82, 0.15)]
    rings = []
    for lv, (h, rad) in enumerate(levels):
        ring = []
        for i in range(sides):
            a = i * math.tau / sides + lv * 0.25
            j = 0.76 + 0.36 * abs(math.sin(i * 3.7 + lv * 2.1))
            ring.append(Vector((math.cos(a) * rad * j, math.sin(a) * rad * j, h)))
        rings.append(ring)
    b.loft(rings[:3], m_rock, True, False, False)
    b.loft(rings[2:], m_ore, False, True, False)
    return b


def build_hangar_bay() -> PartBuilder:
    """Architectural Wipeout showroom hangar bay: beveled 24-sided turntable plinth,
    recessed cyan alignment ring, radial service ribs, curved backdrop structural arches,
    and overhead softbox light strips. Built in Blender coords where +Y maps to raylib -Z (backdrop)."""
    b = PartBuilder("hangar_bay")
    m_floor = b.mat(0x131B26, gloss=9)
    m_deck = b.mat(0x1C2736, gloss=11)
    m_steel = b.mat(0x3E4E60, gloss=12)
    m_ti = b.mat(0x7C8C9E, gloss=13)
    m_cyan = b.mat(*MAT_GLOW_CYAN)
    m_amber = b.mat(*MAT_GLOW_AMBER)
    m_white = b.mat(*MAT_GLOW_WHITE)

    # Outer architectural bay floor slab
    b.add_cylinder(Vector((0.0, 0.0, -0.14)), 4.6, 4.6, 0.06, 24, m_floor, smooth=False)
    # Stepped beveled circular turntable plinth
    b.add_cylinder(Vector((0.0, 0.0, -0.07)), 1.66, 1.54, 0.11, 24, m_steel, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, -0.006)), 1.44, 1.42, 0.022, 24, m_cyan, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.004)), 1.36, 1.34, 0.018, 24, m_deck, smooth=False)
    # Recessed inner center emitter ring
    b.add_cylinder(Vector((0.0, 0.0, 0.014)), 0.72, 0.70, 0.008, 24, m_steel, smooth=False)
    b.add_cylinder(Vector((0.0, 0.0, 0.017)), 0.65, 0.65, 0.005, 24, m_floor, smooth=False)

    # 8 machined radial turntable floor ribs & perimeter amber alignment markers
    for k in range(8):
        a = k * math.tau / 8.0
        b.add_box(
            Vector((math.cos(a) * 1.04, math.sin(a) * 1.04, 0.015)),
            Vector((0.58, 0.032, 0.008)),
            m_ti,
            rot_euler=(0.0, 0.0, a),
        )
        b.add_box(
            Vector((math.cos(a) * 1.60, math.sin(a) * 1.60, -0.005)),
            Vector((0.12, 0.04, 0.024)),
            m_amber,
            rot_euler=(0.0, 0.0, a),
        )

    # Sweeping curved backdrop bay columns & overhead architectural rib arches on +Y (behind ship!)
    for idx, ang_deg in enumerate((-62, -34, -6, 22, 50)):
        ang = math.radians(ang_deg)
        rad = 3.15
        bx = math.sin(ang) * rad - 0.35
        by = math.cos(ang) * rad
        # Vertical tapered structural bay rib pillar
        b.add_box(
            Vector((bx, by, 1.05)),
            Vector((0.20, 0.36, 2.30)),
            m_steel,
            rot_euler=(math.radians(-10), 0.0, -ang),
        )
        # Brushed titanium inner edge flange + glowing vertical bay light strip
        b.add_box(
            Vector((bx - math.sin(ang) * 0.16, by - math.cos(ang) * 0.16, 1.02)),
            Vector((0.055, 0.06, 1.85)),
            m_ti,
            rot_euler=(math.radians(-10), 0.0, -ang),
        )
        b.add_box(
            Vector((bx - math.sin(ang) * 0.20, by - math.cos(ang) * 0.20, 1.08)),
            Vector((0.028, 0.028, 1.55)),
            m_cyan if idx % 2 == 0 else m_white,
            rot_euler=(math.radians(-10), 0.0, -ang),
        )

    # Overhead architectural canopy beam & glowing studio softbox light strips
    b.add_box(Vector((-0.35, 2.55, 2.18)), Vector((5.8, 0.42, 0.18)), m_steel)
    b.add_box(Vector((-0.35, 2.32, 2.08)), Vector((5.2, 0.10, 0.04)), m_white)
    # Rear dark architectural wall panel ribbon with horizontal accent line
    b.add_box(Vector((-0.35, 3.55, 0.90)), Vector((6.8, 0.16, 2.20)), m_floor)
    b.add_box(Vector((-0.35, 3.44, 0.56)), Vector((6.4, 0.04, 0.032)), m_cyan)
    return b


ASSET_BUILDERS = [
    build_gantry_arch,
    build_chevron_pylon,
    build_pickup_pad,
    build_pickup_crystal,
    build_weapon_seeker,
    build_weapon_mine,
    build_prop_turbine_tower,
    build_prop_turbine_rotor,
    build_prop_sea_relay,
    build_prop_sea_stack,
    build_prop_desert_mesa,
    build_prop_desert_spire,
    build_prop_solar_array,
    build_prop_habitat_ring,
    build_prop_habitat_core,
    build_prop_asteroid,
    build_hangar_bay,
]


def main():
    out_dir = sys.argv[-1] if len(sys.argv) > 1 and not sys.argv[-1].endswith(".py") else "/tmp/slipstream_blender"
    render_dir = "/Users/basiclines/.copilot/session-state/22b47ad2-8569-4007-a4dd-2d852bdf85e1/files/blender-renders"
    os.makedirs(out_dir, exist_ok=True)
    os.makedirs(render_dir, exist_ok=True)

    clear_scene()
    setup_studio(1280, 760)

    exported = []
    objs = []
    for i, fn in enumerate(ASSET_BUILDERS):
        builder = fn()
        obj, data = builder.finalize(bake_ao=True, ao_rays=16)
        if data["name"] == "hangar_bay":
            obj.hide_render = True
        else:
            col = i % 4
            row = i // 4
            obj.location = Vector(((col - 1.5) * 2.8, (1.5 - row) * 2.4, 0.25))
            obj.rotation_euler = (0.0, 0.0, math.radians(-24.0))
        objs.append(obj)
        exported.append(data)
        print(f"  {data['name']}: {len(data['verts'])} verts, {len(data['indices'])//3} tris")

    add_camera_aimed((0.0, -13.5, 9.2), (0.0, 0.2, 0.4), lens=36.0)
    render_to(os.path.join(render_dir, "world_assets_sheet.png"))

    with open(os.path.join(out_dir, "world_assets.json"), "w") as f:
        json.dump(exported, f)
    print("Saved world_assets.json and studio contact sheet.")


if __name__ == "__main__":
    main()
