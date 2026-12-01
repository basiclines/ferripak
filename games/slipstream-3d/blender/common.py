"""Shared hard-surface 3D modeling, AO baking, UV livery texture baking, studio rendering,
and SL32 export toolkit for Blender 5.2+."""

import math
import os
import struct
import bpy
import bmesh
import numpy as np
from mathutils import Vector, Matrix
from mathutils.bvhtree import BVHTree

from ship_textures import (
    SURF_KIND_MAP,
    TEX_SIZE,
    bake_ship_texture,
    compute_ship_uv,
)

# Mature aerospace / motorsport material presets: (sRGB hex, gloss 0..15, emit 0..15, surf_kind)
MAT_CARBON = (0x1B2028, 5, 0, "carbon")            # Woven 2x2 twill carbon-fiber monocoque
MAT_CARBON_MID = (0x2A313D, 7, 0, "carbon")        # Satin structural graphite carbon
MAT_GUNMETAL = (0x3D4654, 10, 0, "gunmetal")       # Machined aerospace titanium-grey
MAT_TITANIUM = (0x8A94A3, 12, 0, "titanium")       # Brushed titanium alloy
MAT_ALUMINUM = (0xC0CAD4, 13, 0, "aluminum")       # Brushed structural aluminum
MAT_DARK_RECESS = (0x0A0D12, 2, 0, "recess")       # Deep intake / venturi cavity
MAT_GLASS = (0x070E18, 15, 0, "glass")             # Mirror-smoked fighter-jet canopy glass
MAT_HEAT_TITANIUM = (0x625D6E, 11, 0, "heat")      # Heat-blued exhaust nozzle petals
MAT_COPPER_VENT = (0x8E6444, 10, 0, "copper")      # Heat-exchanger bronze/copper louvres
MAT_GLOW_PLASMA = (0x54E0FF, 15, 14, "glow")       # Recessed ion-thruster plasma core
MAT_GLOW_CYAN = (0x4CE6F5, 15, 13, "glow")         # Precision LED accent strip
MAT_GLOW_AMBER = (0xF5A838, 15, 12, "glow")        # Amber telemetry / brake accent
MAT_GLOW_RED = (0xEE3834, 15, 14, "glow")          # Port nav / brake / mine LED
MAT_GLOW_GREEN = (0x38EE94, 15, 14, "glow")        # Starboard aviation nav LED
MAT_GLOW_WHITE = (0xECF6FF, 15, 13, "glow")        # Crisp white navigation marker

# Legacy aliases used by build_world_assets.py
MAT_CHROME = MAT_ALUMINUM
MAT_BRONZE = MAT_COPPER_VENT


def hex_to_rgb(h: int):
    return (((h >> 16) & 255) / 255.0, ((h >> 8) & 255) / 255.0, (h & 255) / 255.0)


def srgb_to_linear(c: float) -> float:
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


class PartBuilder:
    """Hard-surface bmesh assembler carrying per-face paint, gloss, emissive, and material kind."""

    def __init__(self, name: str):
        self.name = name
        self.bm = bmesh.new()
        self.mat_layer = self.bm.faces.layers.int.new("mat_idx")
        self.materials = []  # list of (rgb_tuple, gloss_0_15, emit_0_15, surf_kind)

    def mat(self, hex_color: int, gloss: int = 10, emit: int = 0, surf_kind: str = "paint") -> int:
        key = (hex_to_rgb(hex_color), max(0, min(15, gloss)), max(0, min(15, emit)), surf_kind)
        for idx, existing in enumerate(self.materials):
            if existing == key:
                return idx
        self.materials.append(key)
        return len(self.materials) - 1

    def tag_faces(self, faces, mat_idx: int, smooth: bool = True):
        for f in faces:
            f[self.mat_layer] = mat_idx
            f.smooth = smooth

    def loft(self, rings, mat_idx: int, cap_start: bool = True, cap_end: bool = True, smooth: bool = True):
        """Loft a closed tube through ordered rings of 3D Vector points (all rings same length).
        Rings should be ordered so outward normals point away from the centerline."""
        n = len(rings[0])
        v_rings = [[self.bm.verts.new(p) for p in ring] for ring in rings]
        created = []
        for r in range(len(v_rings) - 1):
            a, b = v_rings[r], v_rings[r + 1]
            for i in range(n):
                j = (i + 1) % n
                try:
                    f = self.bm.faces.new((a[i], a[j], b[j], b[i]))
                    created.append(f)
                except ValueError:
                    pass
        if cap_start and n >= 3:
            try:
                f = self.bm.faces.new(list(reversed(v_rings[0])))
                created.append(f)
            except ValueError:
                pass
        if cap_end and n >= 3:
            try:
                f = self.bm.faces.new(v_rings[-1])
                created.append(f)
            except ValueError:
                pass
        self.tag_faces(created, mat_idx, smooth=smooth)
        return created

    def loft_chined_hull(self, stations, mat_idx: int, cap_start=True, cap_end=True, smooth=True):
        """Loft a sculptural 12-point beveled Wipeout/F1 fuselage hull from stations:
        each station is (x, z_center, y_center, half_width, y_top, y_bot, chine_y_offset, top_flat)."""
        rings = []
        for st in stations:
            x, zc, yc, hw, yt, yb, chine, flat = st
            hw = max(hw, 0.004)
            tw = hw * flat
            sh_w = hw * min(0.94, flat + (1.0 - flat) * 0.62)
            bw = hw * 0.56
            kw = hw * 0.24
            pts = [
                Vector((x, zc, yc + yt)),
                Vector((x, zc + tw * 0.68, yc + yt * 0.96)),
                Vector((x, zc + sh_w, yc + yt * 0.62 + chine * 0.38)),
                Vector((x, zc + hw, yc + chine + yt * 0.08)),
                Vector((x, zc + hw * 0.96, yc + chine - yb * 0.16)),
                Vector((x, zc + bw, yc - yb * 0.80)),
                Vector((x, zc + kw, yc - yb)),
                Vector((x, zc - kw, yc - yb)),
                Vector((x, zc - bw, yc - yb * 0.80)),
                Vector((x, zc - hw * 0.96, yc + chine - yb * 0.16)),
                Vector((x, zc - hw, yc + chine + yt * 0.08)),
                Vector((x, zc - sh_w, yc + yt * 0.62 + chine * 0.38)),
                Vector((x, zc - tw * 0.68, yc + yt * 0.96)),
            ]
            rings.append(pts)
        return self.loft(rings, mat_idx, cap_start=cap_start, cap_end=cap_end, smooth=True)

    def add_airfoil_wing(self, root_x0, root_x1, tip_x0, tip_x1, root_y, tip_y,
                         root_z, tip_z, root_thick, tip_thick, mat_idx: int,
                         mirror: bool = True, winglet_h: float = 0.0, winglet_mat: int = None,
                         endplate_style: bool = False):
        """Knife-edged swept aero wing with beveled airfoil profile and optional sculpted F1 endplate."""
        sides = (-1.0, 1.0) if mirror else (1.0,)
        for s in sides:
            def section(x0, x1, y, z, th):
                xm_f = x0 + (x1 - x0) * 0.74
                xm_m = x0 + (x1 - x0) * 0.48
                xm_b = x0 + (x1 - x0) * 0.22
                return [
                    Vector((x1, y, z)),
                    Vector((xm_f, y, z + th * 0.66)),
                    Vector((xm_m, y, z + th * 0.60)),
                    Vector((xm_b, y, z + th * 0.34)),
                    Vector((x0, y, z - th * 0.05)),
                    Vector((xm_b, y, z - th * 0.28)),
                    Vector((xm_m, y, z - th * 0.34)),
                    Vector((xm_f, y, z - th * 0.30)),
                ]
            mid_x0 = (root_x0 + tip_x0) * 0.5
            mid_x1 = (root_x1 + tip_x1) * 0.5
            mid_y = (root_y + tip_y) * 0.5
            mid_z = (root_z + tip_z) * 0.5 + 0.004
            mid_th = (root_thick + tip_thick) * 0.52
            r0 = section(root_x0, root_x1, root_y * s, root_z, root_thick)
            r1 = section(mid_x0, mid_x1, mid_y * s, mid_z, mid_th)
            r2 = section(tip_x0, tip_x1, tip_y * s, tip_z, tip_thick)
            if s < 0:
                self.loft([r2, r1, r0], mat_idx, cap_start=True, cap_end=True, smooth=True)
            else:
                self.loft([r0, r1, r2], mat_idx, cap_start=True, cap_end=True, smooth=True)

            if abs(winglet_h) > 0.005:
                wm = winglet_mat if winglet_mat is not None else mat_idx
                sign_h = 1.0 if winglet_h > 0 else -1.0
                h = abs(winglet_h)
                cant = 0.025 if endplate_style else 0.042
                b_ring = [
                    Vector((tip_x1 + 0.012, tip_y * s, tip_z - sign_h * 0.026)),
                    Vector((tip_x0 + (tip_x1 - tip_x0) * 0.45, (tip_y + 0.013) * s, tip_z - sign_h * 0.026)),
                    Vector((tip_x0 - 0.032, tip_y * s, tip_z - sign_h * 0.026)),
                    Vector((tip_x0 + (tip_x1 - tip_x0) * 0.45, (tip_y - 0.013) * s, tip_z - sign_h * 0.026)),
                ]
                t_ring = [
                    Vector((tip_x0 + (tip_x1 - tip_x0) * (0.68 if endplate_style else 0.45), (tip_y + cant) * s, tip_z + sign_h * h)),
                    Vector((tip_x0 + (tip_x1 - tip_x0) * 0.32, (tip_y + cant + 0.009) * s, tip_z + sign_h * h)),
                    Vector((tip_x0 - 0.085, (tip_y + cant) * s, tip_z + sign_h * h)),
                    Vector((tip_x0 + (tip_x1 - tip_x0) * 0.32, (tip_y + cant - 0.009) * s, tip_z + sign_h * h)),
                ]
                self.loft([b_ring, t_ring] if sign_h > 0 else [t_ring, b_ring], wm, True, True, False)

    def add_flush_canopy(self, x_back, x_front, z_base, height, half_w,
                         glass_mat: int, frame_mat: int, spine_mat: int = None):
        """High-craft fighter-jet smoked canopy with smooth curved visor glass, metallic canopy
        bow frame ribs, recessed carbon cockpit coaming, HUD combiner bar, and dorsal fairing."""
        ti_mat = self.mat(*MAT_TITANIUM)
        hud_mat = self.mat(*MAT_GLOW_CYAN)
        steps = 8
        segs = 10
        rings = []
        for s in range(steps):
            t = s / (steps - 1)
            x = x_back + (x_front - x_back) * t
            profile = math.sin(t * math.pi) ** 0.65 * (1.0 - 0.20 * t)
            w = max(0.006, half_w * profile)
            h = max(0.005, height * profile)
            ring = []
            for k in range(segs):
                ang = (k / segs) * math.tau
                ry = math.sin(ang) * w
                rz = math.cos(ang) * h
                if rz < 0:
                    rz *= 0.14
                ring.append(Vector((x, ry, z_base + rz)))
            rings.append(ring)
        self.loft(rings, glass_mat, True, True, smooth=True)

        # Physical structural canopy windscreen bow & mid-canopy frame arch
        for t_bow, bw in ((0.64, 0.011), (0.36, 0.009)):
            xb = x_back + (x_front - x_back) * t_bow
            prof = math.sin(t_bow * math.pi) ** 0.65 * (1.0 - 0.20 * t_bow)
            w = (half_w * prof) + 0.004
            h = (height * prof) + 0.004
            arch_pts = []
            for k in range(7):
                ang = -math.pi * 0.46 + (k / 6.0) * math.pi * 0.92
                arch_pts.append(Vector((xb, math.sin(ang) * w, z_base + math.cos(ang) * h)))
            for k in range(len(arch_pts) - 1):
                self.add_strut(arch_pts[k], arch_pts[k + 1], bw * 0.55, bw * 0.42, frame_mat, mirror=False)

        self.add_box(
            Vector((x_front - 0.09, 0.0, z_base + height * 0.22)),
            Vector((0.025, half_w * 0.55, 0.008)),
            hud_mat,
        )

        collar = []
        for s in range(6):
            t = s / 5.0
            x = x_back - 0.06 + (x_front - x_back + 0.11) * t
            p = math.sin(t * math.pi) ** 0.58
            w = max(0.012, (half_w + 0.024) * (0.28 + 0.80 * p))
            collar.append([
                Vector((x, 0.0, z_base + 0.018 * p)),
                Vector((x, w * 0.82, z_base + 0.014 * p)),
                Vector((x, w, z_base + 0.005)),
                Vector((x, w * 0.94, z_base - 0.024)),
                Vector((x, 0.0, z_base - 0.028)),
                Vector((x, -w * 0.94, z_base - 0.024)),
                Vector((x, -w, z_base + 0.005)),
                Vector((x, -w * 0.82, z_base + 0.014 * p)),
            ])
        self.loft(collar, frame_mat, True, True, False)

        sm = spine_mat if spine_mat is not None else frame_mat
        self.loft_chined_hull([
            (x_back - 0.28, 0.0, z_base - 0.006, half_w * 0.62, height * 0.40, 0.02, 0.0, 0.55),
            (x_back - 0.07, 0.0, z_base + 0.005, half_w * 0.86, height * 0.74, 0.02, 0.0, 0.50),
            (x_back + 0.09, 0.0, z_base + 0.002, half_w * 0.52, height * 0.44, 0.02, 0.0, 0.45),
        ], sm, True, True, True)
        self.add_box(Vector((x_back - 0.06, 0.0, z_base + height * 0.78)), Vector((0.08, 0.022, 0.014)), ti_mat)

    def add_airbrakes(self, x_back, x_front, y_offset, z_top, width, flap_mat: int, mirror: bool = True):
        """Iconic Wipeout articulated rear-deck composite airbrake flaps on recessed pockets
        with twin brushed titanium hydraulic actuator pushrods."""
        dark_mat = self.mat(*MAT_DARK_RECESS)
        ti_mat = self.mat(*MAT_TITANIUM)
        length = x_front - x_back
        cx = (x_back + x_front) * 0.5
        for s in ((-1.0, 1.0) if mirror else (1.0,)):
            yc = y_offset * s
            self.add_box(Vector((cx, yc, z_top - 0.006)), Vector((length * 1.04, width * 1.06, 0.014)), dark_mat)
            self.add_box(
                Vector((cx - 0.01, yc, z_top + 0.014)),
                Vector((length, width, 0.012)),
                flap_mat,
                rot_euler=(0.0, math.radians(-13.0), 0.0),
            )
            for dy in (-width * 0.28, width * 0.28):
                self.add_strut(
                    Vector((x_front - 0.02, yc + dy, z_top - 0.003)),
                    Vector((x_back + 0.04, yc + dy, z_top + 0.022)),
                    0.006, 0.006, ti_mat, mirror=False,
                )

    def add_stealth_nozzle(self, x_rear, x_front, y_offset, z_offset, w_half, h_half,
                           shroud_mat: int, frame_mat: int, glow_mat: int,
                           mirror: bool = True, hex_style: bool = False):
        """High-detail F-22/Wipeout thrust-vectoring nozzle with armored outer cowling,
        discrete staggered overlapping heat-blued titanium feather petals, dark combustion throat,
        recessed plasma ion ring, and central metallic turbine exhaust cone."""
        heat_mat = self.mat(*MAT_HEAT_TITANIUM)
        dark_mat = self.mat(*MAT_DARK_RECESS)
        ti_mat = self.mat(*MAT_TITANIUM)
        for s in ((-1.0, 1.0) if mirror else (1.0,)):
            yc = y_offset * s
            zc = z_offset
            length = x_front - x_rear

            def profile(x, sx, sy):
                w = w_half * sx
                h = h_half * sy
                if hex_style:
                    return [
                        Vector((x, yc - w * 0.55, zc + h)),
                        Vector((x, yc + w * 0.55, zc + h)),
                        Vector((x, yc + w, zc)),
                        Vector((x, yc + w * 0.55, zc - h)),
                        Vector((x, yc - w * 0.55, zc - h)),
                        Vector((x, yc - w, zc)),
                    ]
                cw = w * 0.78
                ch = h * 0.72
                return [
                    Vector((x, yc - cw, zc + h)),
                    Vector((x, yc + cw, zc + h)),
                    Vector((x, yc + w, zc + ch)),
                    Vector((x, yc + w, zc - ch)),
                    Vector((x, yc + cw, zc - h)),
                    Vector((x, yc - cw, zc - h)),
                    Vector((x, yc - w, zc - ch)),
                    Vector((x, yc - w, zc + ch)),
                ]

            self.loft([
                profile(x_rear + length * 0.24, 1.05, 1.05),
                profile(x_rear + length * 0.65, 1.10, 1.10),
                profile(x_front, 0.74, 0.72),
            ], shroud_mat, True, True, False)

            self.loft([
                profile(x_rear, 0.86, 0.82),
                profile(x_rear + length * 0.14, 0.99, 0.96),
                profile(x_rear + length * 0.26, 0.95, 0.92),
            ], heat_mat, False, True, False)

            n_petals = 6 if hex_style else 8
            for k in range(n_petals):
                ang = (k + 0.5) * math.tau / n_petals
                py = yc + math.cos(ang) * w_half * 0.84
                pz = zc + math.sin(ang) * h_half * 0.80
                pm = heat_mat if (k % 2 == 0) else frame_mat
                self.add_box(
                    Vector((x_rear - 0.018, py, pz)),
                    Vector((0.062, w_half * 0.44, 0.011)),
                    pm,
                    rot_euler=(ang + math.pi * 0.5, 0.0, 0.0),
                )

            self.loft([
                profile(x_rear + 0.002, 0.64, 0.57),
                profile(x_rear + 0.075, 0.52, 0.46),
            ], dark_mat, False, True, False)
            self.loft([
                profile(x_rear + 0.010, 0.54, 0.46),
                profile(x_rear + 0.036, 0.46, 0.38),
            ], glow_mat, True, True, False)
            self.add_cylinder(
                Vector((x_rear + 0.025, yc, zc)),
                min(w_half, h_half) * 0.24, 0.006, 0.055, 6, ti_mat,
                rot_euler=(0.0, -math.pi * 0.5, 0.0), smooth=False,
            )

    def add_intake_duct(self, x_back, x_front, y_offset, z_offset, w_half, h_half,
                        shroud_mat: int, mirror: bool = True):
        """Swept fighter-jet side air intake hood with beveled lip, dark tunnel, and splitter vanes."""
        dark_mat = self.mat(*MAT_DARK_RECESS)
        carbon_mat = self.mat(*MAT_CARBON)
        ti_mat = self.mat(*MAT_TITANIUM)
        for s in ((-1.0, 1.0) if mirror else (1.0,)):
            yc = y_offset * s
            r_back = [
                Vector((x_back, yc - w_half * 0.72, z_offset + h_half * 0.92)),
                Vector((x_back, yc + w_half * 0.72, z_offset + h_half * 0.92)),
                Vector((x_back, yc + w_half, z_offset - h_half * 0.72)),
                Vector((x_back, yc - w_half, z_offset - h_half * 0.72)),
            ]
            r_front = [
                Vector((x_front + 0.048, yc - w_half * 0.86, z_offset + h_half)),
                Vector((x_front + 0.048, yc + w_half * 0.86, z_offset + h_half)),
                Vector((x_front - 0.032, yc + w_half, z_offset - h_half * 0.86)),
                Vector((x_front - 0.032, yc - w_half, z_offset - h_half * 0.86)),
            ]
            self.loft([r_back, r_front], shroud_mat, True, False, False)
            self.add_box(Vector((x_front - 0.01, yc, z_offset)), Vector((0.065, w_half * 1.52, h_half * 1.38)), dark_mat)
            self.add_box(Vector((x_front + 0.018, yc, z_offset + h_half * 0.14)), Vector((0.088, w_half * 1.58, 0.008)), carbon_mat)
            self.add_box(Vector((x_front + 0.008, yc, z_offset)), Vector((0.072, 0.008, h_half * 1.44)), ti_mat)

    def add_radiator_bay(self, x_back, x_front, z_top, width, slats: int, frame_mat: int, fin_mat: int):
        """Exposed recessed mechanical radiator/reactor bay with perimeter rails, twin coolant pipes,
        and angled machined heat-exchanger louvres."""
        dark_mat = self.mat(*MAT_DARK_RECESS)
        ti_mat = self.mat(*MAT_ALUMINUM)
        length = x_front - x_back
        cx = (x_back + x_front) * 0.5
        self.add_box(Vector((cx, 0.0, z_top - 0.014)), Vector((length, width, 0.028)), dark_mat)
        for s in (-1.0, 1.0):
            self.add_box(Vector((cx, (width * 0.5 + 0.014) * s, z_top + 0.002)), Vector((length + 0.035, 0.022, 0.028)), frame_mat)
            self.add_cylinder(
                Vector((cx, width * 0.36 * s, z_top + 0.004)),
                0.008, 0.008, length * 0.94, 6, ti_mat,
                rot_euler=(0.0, math.pi * 0.5, 0.0), smooth=False,
            )
        for k in range(slats):
            t = (k + 0.5) / slats
            x = x_back + t * length
            self.add_box(
                Vector((x, 0.0, z_top + 0.002)),
                Vector((length / slats * 0.44, width * 0.88, 0.012)),
                fin_mat,
                rot_euler=(0.0, math.radians(16.0), 0.0),
            )

    def add_diffuser_fins(self, x_rear, y_half, z_base, height, count: int, mat_idx: int):
        """F1-style multi-strake rear under-floor venturi diffuser fins + horizontal splitter tray."""
        carb_mat = self.mat(*MAT_CARBON)
        self.add_box(Vector((x_rear + 0.07, 0.0, z_base - height * 0.45)), Vector((0.18, y_half * 2.15, 0.009)), carb_mat)
        for i in range(count):
            t = (i / max(1, count - 1)) * 2.0 - 1.0 if count > 1 else 0.0
            self.add_box(Vector((x_rear + 0.06, t * y_half, z_base)), Vector((0.19, 0.009, height)), mat_idx)

    def add_ag_pads(self, front_x: float, rear_x: float, rear_y: float, z_bot: float):
        """Ventral magnetic anti-grav repulsor emitter pads."""
        ti_mat = self.mat(*MAT_GUNMETAL)
        glow_mat = self.mat(*MAT_GLOW_CYAN)
        for px, py, rad in ((front_x, 0.0, 0.055), (rear_x, -rear_y, 0.068), (rear_x, rear_y, 0.068)):
            self.add_cylinder(Vector((px, py, z_bot)), rad, rad * 0.88, 0.014, 8, ti_mat, smooth=False)
            self.add_cylinder(Vector((px, py, z_bot - 0.006)), rad * 0.64, rad * 0.64, 0.006, 8, glow_mat, smooth=False)

    def add_nose_pitot(self, x_tip: float, z_tip: float):
        """Precision machined titanium nose telemetry pitot probe."""
        ti_mat = self.mat(*MAT_ALUMINUM)
        self.add_cylinder(
            Vector((x_tip + 0.048, 0.0, z_tip)),
            0.0055, 0.0018, 0.11, 6, ti_mat,
            rot_euler=(0.0, math.pi * 0.5, 0.0), smooth=False,
        )

    def add_nav_strobes(self, x: float, y_wingtip: float, z: float):
        """Aviation port (red) and starboard (emerald-green) wingtip micro position beacons."""
        m_port = self.mat(*MAT_GLOW_RED)
        m_stbd = self.mat(*MAT_GLOW_GREEN)
        self.add_box(Vector((x, y_wingtip, z)), Vector((0.055, 0.010, 0.012)), m_port)
        self.add_box(Vector((x, -y_wingtip, z)), Vector((0.055, 0.010, 0.012)), m_stbd)

    def add_bargeboards(self, x_back: float, x_front: float, y_offset: float, z_base: float, height: float, mat_idx: int):
        """F1-style twin-vane curved carbon aero bargeboards flanking the sidepods."""
        length = x_front - x_back
        cx = (x_back + x_front) * 0.5
        for s in (-1.0, 1.0):
            self.add_box(
                Vector((cx, y_offset * s, z_base)),
                Vector((length, 0.008, height)),
                mat_idx,
                rot_euler=(0.0, 0.0, math.radians(-10.0 * s)),
            )
            self.add_box(
                Vector((cx + length * 0.18, (y_offset + 0.026) * s, z_base - 0.004)),
                Vector((length * 0.64, 0.007, height * 0.78)),
                mat_idx,
                rot_euler=(0.0, 0.0, math.radians(-14.0 * s)),
            )

    def add_box(self, center: Vector, size: Vector, mat_idx: int, rot_euler=(0.0, 0.0, 0.0), smooth=False):
        m = Matrix.Translation(center) @ Matrix.Rotation(rot_euler[2], 4, 'Z') \
            @ Matrix.Rotation(rot_euler[1], 4, 'Y') @ Matrix.Rotation(rot_euler[0], 4, 'X') \
            @ Matrix.Diagonal((size.x, size.y, size.z, 1.0))
        res = bmesh.ops.create_cube(self.bm, size=1.0, matrix=m)
        verts = set(res["verts"])
        faces = [f for f in self.bm.faces if all(v in verts for v in f.verts)]
        self.tag_faces(faces, mat_idx, smooth=smooth)
        return faces

    def add_cylinder(self, center: Vector, radius_bot: float, radius_top: float, height: float,
                     sides: int, mat_idx: int, rot_euler=(0.0, 0.0, 0.0), smooth=True):
        m = Matrix.Translation(center) @ Matrix.Rotation(rot_euler[2], 4, 'Z') \
            @ Matrix.Rotation(rot_euler[1], 4, 'Y') @ Matrix.Rotation(rot_euler[0], 4, 'X')
        res = bmesh.ops.create_cone(
            self.bm, cap_ends=True, cap_tris=False, segments=sides,
            radius1=radius_bot, radius2=radius_top, depth=height, matrix=m,
        )
        verts = set(res["verts"])
        faces = [f for f in self.bm.faces if all(v in verts for v in f.verts)]
        self.tag_faces(faces, mat_idx, smooth=smooth)
        return faces

    def add_strut(self, a: Vector, b: Vector, w: float, h: float, mat_idx: int, mirror: bool = True):
        for s in ((-1.0, 1.0) if mirror else (1.0,)):
            pa = Vector((a.x, a.y * s, a.z))
            pb = Vector((b.x, b.y * s, b.z))
            delta = pb - pa
            if delta.length < 1e-4:
                continue
            fwd = delta.normalized()
            up = Vector((0, 0, 1))
            if abs(fwd.dot(up)) > 0.95:
                up = Vector((1, 0, 0))
            side = fwd.cross(up).normalized()
            up2 = side.cross(fwd).normalized()
            r0 = [pa + side * w + up2 * h, pa - side * w + up2 * h, pa - side * w - up2 * h, pa + side * w - up2 * h]
            r1 = [pb + side * w + up2 * h, pb - side * w + up2 * h, pb - side * w - up2 * h, pb + side * w - up2 * h]
            self.loft([r0, r1], mat_idx, True, True, False)

    def add_stripe(self, stations, mat_idx: int):
        """Thin raised accent/livery stripe along (x, y_half, z) stations."""
        rings = []
        for x, hw, z, th in stations:
            hw = max(hw, 0.004)
            rings.append([
                Vector((x, -hw, z)),
                Vector((x, hw, z)),
                Vector((x, hw * 0.92, z + th)),
                Vector((x, -hw * 0.92, z + th)),
            ])
        self.loft(rings, mat_idx, True, True, False)

    def finalize(self, bake_ao: bool = True, ao_rays: int = 24, livery: dict = None, tex_out_path: str = None):
        """Fix outward normals, bake ray-traced Ambient Occlusion, optionally bake a 512x512 RGBA
        aerospace livery texture (used identically in Blender Eevee AND Pi 3 GLES2), and export SL32."""
        bmesh.ops.recalc_face_normals(self.bm, faces=self.bm.faces)
        self.bm.verts.ensure_lookup_table()
        self.bm.faces.ensure_lookup_table()

        ao_by_vert = {}
        if bake_ao and len(self.bm.faces) > 0:
            bvh = BVHTree.FromBMesh(self.bm)
            dirs = []
            for k in range(ao_rays):
                y = (k + 0.5) / ao_rays
                r = math.sqrt(max(0.0, 1.0 - y * y))
                phi = k * 2.39996323
                dirs.append((math.cos(phi) * r, math.sin(phi) * r, y))
            self.bm.normal_update()
            for v in self.bm.verts:
                n = v.normal
                if n.length < 1e-4:
                    ao_by_vert[v.index] = 1.0
                    continue
                n = n.normalized()
                ref = Vector((0, 0, 1)) if abs(n.z) < 0.9 else Vector((1, 0, 0))
                t1 = n.cross(ref).normalized()
                t2 = n.cross(t1).normalized()
                hits = 0
                origin = v.co + n * 0.008
                for dx, dy, dz in dirs:
                    ray = t1 * dx + t2 * dy + n * dz
                    loc, _, _, dist = bvh.ray_cast(origin, ray, 0.65)
                    if loc is not None and dist < 0.65:
                        hits += 1
                ao_by_vert[v.index] = 1.0 - 0.58 * (hits / ao_rays)
        else:
            for v in self.bm.verts:
                ao_by_vert[v.index] = 1.0

        mesh = bpy.data.meshes.new(self.name)
        mat_indices = [f[self.mat_layer] for f in self.bm.faces]
        self.bm.to_mesh(mesh)
        self.bm.free()

        for poly, m_idx in zip(mesh.polygons, mat_indices):
            poly.material_index = m_idx
        mesh.calc_loop_triangles()
        mesh.corner_normals

        is_textured_ship = livery is not None
        uv_layer = mesh.uv_layers.new(name="UVMap")

        for poly in mesh.polygons:
            fn = poly.normal
            rgb_p, _gp, emit_p, skind_p = self.materials[poly.material_index]
            for li in poly.loop_indices:
                vi = mesh.loops[li].vertex_index
                co = mesh.vertices[vi].co
                if is_textured_ship:
                    u, v = compute_ship_uv(co, fn, surf_kind=skind_p, emit=emit_p, rgb=rgb_p)
                else:
                    if abs(fn.z) >= 0.5:
                        u, v = (co.x * 0.5 + 0.5) % 1.0, (co.y * 0.5 + 0.5) % 1.0
                    elif abs(fn.x) >= 0.5:
                        u, v = (co.y * 0.5 + 0.5) % 1.0, (co.z * 0.5 + 0.5) % 1.0
                    else:
                        u, v = (co.x * 0.5 + 0.5) % 1.0, (co.z * 0.5 + 0.5) % 1.0
                uv_layer.data[li].uv = (u, v)

        if is_textured_ship:
            tris_for_bake = []
            for tri in mesh.loop_triangles:
                poly = mesh.polygons[tri.polygon_index]
                rgb, gloss, emit, skind = self.materials[poly.material_index]
                if skind in ("glow", "recess") or emit > 4 or poly.normal.z <= -0.44:
                    continue
                k_id = SURF_KIND_MAP.get(skind, 1)
                uvs = [uv_layer.data[li].uv for li in tri.loops]
                cos = [mesh.vertices[mesh.loops[li].vertex_index].co for li in tri.loops]
                if poly.normal.z >= 0.44:
                    prio = (cos[0].z + cos[1].z + cos[2].z) / 3.0
                else:
                    prio = (abs(cos[0].y) + abs(cos[1].y) + abs(cos[2].y)) / 3.0
                tris_for_bake.append((
                    (uvs[0].x, uvs[0].y),
                    (uvs[1].x, uvs[1].y),
                    (uvs[2].x, uvs[2].y),
                    rgb,
                    k_id,
                    gloss / 15.0,
                    emit / 15.0,
                    prio,
                ))

            rgba_u8 = bake_ship_texture(tris_for_bake, livery, size=TEX_SIZE)
            if tex_out_path:
                os.makedirs(os.path.dirname(tex_out_path), exist_ok=True)
                bimg = bpy.data.images.new(f"{self.name}_tex", width=TEX_SIZE, height=TEX_SIZE, alpha=True)
                flipped = np.flipud(rgba_u8).astype(np.float32) / 255.0
                bimg.pixels.foreach_set(flipped.ravel())
                bimg.filepath_raw = tex_out_path
                bimg.file_format = "PNG"
                bimg.save()
                bimg.pack()

                bmat = bpy.data.materials.new(f"{self.name}_livery")
                bmat.use_nodes = True
                nt = bmat.node_tree
                bsdf = nt.nodes.get("Principled BSDF")
                tex_node = nt.nodes.new("ShaderNodeTexImage")
                tex_node.image = bimg
                nt.links.new(tex_node.outputs["Color"], bsdf.inputs["Base Color"])

                ramp_r = nt.nodes.new("ShaderNodeMapRange")
                ramp_r.inputs["From Min"].default_value = 0.0
                ramp_r.inputs["From Max"].default_value = 0.84
                ramp_r.inputs["To Min"].default_value = 0.78
                ramp_r.inputs["To Max"].default_value = 0.12
                nt.links.new(tex_node.outputs["Alpha"], ramp_r.inputs["Value"])
                nt.links.new(ramp_r.outputs["Result"], bsdf.inputs["Roughness"])

                ramp_m = nt.nodes.new("ShaderNodeMapRange")
                ramp_m.inputs["From Min"].default_value = 0.35
                ramp_m.inputs["From Max"].default_value = 0.84
                ramp_m.inputs["To Min"].default_value = 0.10
                ramp_m.inputs["To Max"].default_value = 0.72
                nt.links.new(tex_node.outputs["Alpha"], ramp_m.inputs["Value"])
                nt.links.new(ramp_m.outputs["Result"], bsdf.inputs["Metallic"])

                emit_gate = nt.nodes.new("ShaderNodeMapRange")
                emit_gate.inputs["From Min"].default_value = 0.90
                emit_gate.inputs["From Max"].default_value = 0.96
                emit_gate.inputs["To Min"].default_value = 0.0
                emit_gate.inputs["To Max"].default_value = 5.0
                nt.links.new(tex_node.outputs["Alpha"], emit_gate.inputs["Value"])
                nt.links.new(tex_node.outputs["Color"], bsdf.inputs["Emission Color"])
                nt.links.new(emit_gate.outputs["Result"], bsdf.inputs["Emission Strength"])

                mesh.materials.clear()
                mesh.materials.append(bmat)
                for poly in mesh.polygons:
                    poly.material_index = 0
        else:
            for idx, (rgb, gloss, emit, _sk) in enumerate(self.materials):
                bmat = bpy.data.materials.new(f"{self.name}_m{idx}")
                bmat.use_nodes = True
                bsdf = bmat.node_tree.nodes.get("Principled BSDF")
                lin = tuple(srgb_to_linear(c) for c in rgb)
                bsdf.inputs["Base Color"].default_value = (lin[0], lin[1], lin[2], 1.0)
                bsdf.inputs["Roughness"].default_value = max(0.08, 1.0 - gloss / 16.0)
                bsdf.inputs["Metallic"].default_value = 0.72 if gloss >= 10 else (0.35 if gloss >= 7 else 0.05)
                if emit > 0:
                    bsdf.inputs["Emission Color"].default_value = (lin[0], lin[1], lin[2], 1.0)
                    bsdf.inputs["Emission Strength"].default_value = 2.5 + emit * 0.5
                mesh.materials.append(bmat)

        verts_out = []
        indices_out = []
        vert_map = {}

        for tri in mesh.loop_triangles:
            poly = mesh.polygons[tri.polygon_index]
            orig_mi = mat_indices[tri.polygon_index]
            rgb, gloss, emit, _sk = self.materials[orig_mi]
            rough_emit = ((gloss & 0xF) << 4) | (emit & 0xF)
            face_n = poly.normal
            for li in tri.loops:
                vi = mesh.loops[li].vertex_index
                co = mesh.vertices[vi].co
                cn = mesh.corner_normals[li].vector if poly.use_smooth else face_n
                if cn.dot(face_n) < 0.78:
                    cn = face_n
                cn = cn.normalized() if cn.length > 1e-5 else Vector((0, 0, 1))
                ao = 1.0 if emit > 4 else ao_by_vert.get(vi, 1.0)

                if is_textured_ship:
                    ao_b = max(0, min(255, round(ao * 255)))
                    r = g = b = ao_b
                else:
                    r = max(0, min(255, round(rgb[0] * ao * 255)))
                    g = max(0, min(255, round(rgb[1] * ao * 255)))
                    b = max(0, min(255, round(rgb[2] * ao * 255)))

                if emit > 0:
                    mat_a = round((0.92 + (emit / 15.0) * 0.08) * 255)
                else:
                    mat_a = round((gloss / 15.0) * 0.84 * 255)

                uv = uv_layer.data[li].uv
                u16 = max(0, min(65535, round(uv.x * 65535)))
                v16 = max(0, min(65535, round((1.0 - uv.y) * 65535)))

                rx, ry, rz = co.x, co.z, -co.y
                nx = max(-127, min(127, round(cn.x * 127)))
                ny = max(-127, min(127, round(cn.z * 127)))
                nz = max(-127, min(127, round(-cn.y * 127)))

                key = (
                    round(rx, 4), round(ry, 4), round(rz, 4),
                    nx, ny, nz, rough_emit, u16, v16, r, g, b, mat_a,
                )
                idx = vert_map.get(key)
                if idx is None:
                    idx = len(verts_out)
                    vert_map[key] = idx
                    verts_out.append((rx, ry, rz, nx, ny, nz, rough_emit, u16, v16, r, g, b, mat_a))
                indices_out.append(idx)

        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj, {
            "name": self.name,
            "verts": verts_out,
            "indices": indices_out,
        }


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def setup_studio(res_x: int = 1280, res_y: int = 720):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"

    # Dark studio world backdrop with cool rim ambient
    world = bpy.data.worlds.new("Studio")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (0.025, 0.042, 0.072, 1.0)
    bg.inputs["Strength"].default_value = 0.7

    # Three-point automotive/sci-fi studio lights (warm key, cool fill, bright cyan rim)
    def add_light(name, loc, rot_deg, energy, color, size=6.0):
        ld = bpy.data.lights.new(name, type="AREA")
        ld.energy = energy
        ld.color = color
        ld.size = size
        lo = bpy.data.objects.new(name, ld)
        lo.location = loc
        lo.rotation_euler = tuple(math.radians(a) for a in rot_deg)
        bpy.context.collection.objects.link(lo)

    add_light("Key", (5.5, -7.5, 8.5), (45, 0, 35), 900.0, (1.0, 0.96, 0.91), 9.0)
    add_light("KeyR", (-5.5, -7.5, 8.5), (45, 0, -35), 780.0, (0.94, 0.97, 1.0), 9.0)
    add_light("Fill", (0.0, 6.5, 6.0), (55, 0, 180), 420.0, (0.65, 0.84, 1.0), 12.0)
    add_light("Rim", (0.0, 5.0, 4.5), (68, 0, 180), 650.0, (0.58, 0.94, 1.0), 10.0)

    # Subtle reflective studio floor
    bpy.ops.mesh.primitive_plane_add(size=60.0, location=(0.0, 0.0, -0.35))
    floor = bpy.context.active_object
    fmat = bpy.data.materials.new("StudioFloor")
    fmat.use_nodes = True
    bsdf = fmat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (0.022, 0.034, 0.052, 1.0)
    bsdf.inputs["Roughness"].default_value = 0.52
    bsdf.inputs["Metallic"].default_value = 0.18
    floor.data.materials.append(fmat)


def add_camera_aimed(location, target, lens=50.0):
    cam_data = bpy.data.cameras.new("Cam")
    cam_data.lens = lens
    cam_obj = bpy.data.objects.new("Cam", cam_data)
    cam_obj.location = Vector(location)
    direction = Vector(target) - cam_obj.location
    cam_obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam_obj)
    bpy.context.scene.camera = cam_obj
    return cam_obj


def render_to(filepath: str):
    os.makedirs(os.path.dirname(filepath), exist_ok=True)
    bpy.context.scene.render.filepath = filepath
    bpy.ops.render.render(write_still=True)


def write_sl3d_bundle(filepath: str, meshes: list):
    """Packs exported Blender meshes into compact SL32 binary format (24 bytes/vert with UVs)."""
    buf = bytearray()
    buf.extend(b"SL32")
    buf.extend(struct.pack("<H", len(meshes)))
    total_verts = 0
    total_tris = 0
    for m in meshes:
        name_b = m["name"].encode("ascii")
        verts = m["verts"]
        indices = m["indices"]
        assert len(verts) <= 65535, f"{m['name']} exceeds u16 vertices: {len(verts)}"
        buf.extend(struct.pack("<B", len(name_b)))
        buf.extend(name_b)
        buf.extend(struct.pack("<II", len(verts), len(indices)))
        for v in verts:
            # pos (3*f32), normal (3*i8), rough_emit (u8), uv (2*u16), rgba (4*u8) = 24 bytes
            buf.extend(struct.pack("<3f3bB2H4B", *v))
        for idx in indices:
            buf.extend(struct.pack("<H", idx))
        total_verts += len(verts)
        total_tris += len(indices) // 3
    with open(filepath, "wb") as f:
        f.write(buf)
    print(f"Wrote {filepath}: {len(meshes)} meshes, {total_verts} verts, {total_tris} tris, {len(buf):,} bytes")
