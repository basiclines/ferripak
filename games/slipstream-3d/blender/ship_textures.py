"""Procedural 512x512 aerospace livery, carbon weave, brushed titanium, panel seam,
rivet, stencil, and clear-coat gloss/emissive texture baker for Slipstream 3D ships.
Uses pure NumPy so it runs directly inside Blender 5.2+ AND feeds both Blender Eevee
previews and the Raspberry Pi 3 OpenGL ES 2.0 renderer identically."""

import math
import numpy as np

TEX_SIZE = 512

# Surface kind IDs for masked procedural micro-detail
KIND_EMPTY = 0
KIND_PAINT = 1
KIND_ACCENT = 2
KIND_CARBON = 3
KIND_TITANIUM = 4
KIND_GUNMETAL = 5
KIND_HEAT = 6
KIND_COPPER = 7
KIND_RECESS = 8
KIND_GLASS = 9
KIND_GLOW = 10

SURF_KIND_MAP = {
    "paint": KIND_PAINT,
    "accent": KIND_ACCENT,
    "carbon": KIND_CARBON,
    "titanium": KIND_TITANIUM,
    "aluminum": KIND_TITANIUM,
    "gunmetal": KIND_GUNMETAL,
    "heat": KIND_HEAT,
    "copper": KIND_COPPER,
    "recess": KIND_RECESS,
    "glass": KIND_GLASS,
    "glow": KIND_GLOW,
}

# Crisp 5x7 geometric aerospace stencil digit bitmaps (0..9)
DIGITS_5X7 = {
    "0": [
        "01110",
        "11011",
        "10001",
        "10001",
        "10001",
        "11011",
        "01110",
    ],
    "1": [
        "00110",
        "01110",
        "00110",
        "00110",
        "00110",
        "00110",
        "01111",
    ],
    "2": [
        "01110",
        "11011",
        "00011",
        "00110",
        "01100",
        "11000",
        "11111",
    ],
    "3": [
        "11110",
        "00011",
        "00011",
        "01110",
        "00011",
        "00011",
        "11110",
    ],
    "4": [
        "10011",
        "10011",
        "10011",
        "11111",
        "00011",
        "00011",
        "00011",
    ],
    "5": [
        "11111",
        "11000",
        "11110",
        "00011",
        "00011",
        "11011",
        "01110",
    ],
    "6": [
        "01111",
        "11000",
        "11110",
        "11011",
        "11011",
        "11011",
        "01110",
    ],
    "7": [
        "11111",
        "00011",
        "00110",
        "00110",
        "01100",
        "01100",
        "01100",
    ],
    "8": [
        "01110",
        "11011",
        "11011",
        "01110",
        "11011",
        "11011",
        "01110",
    ],
    "9": [
        "01110",
        "11011",
        "11011",
        "01111",
        "00011",
        "00011",
        "11110",
    ],
}


def hex_rgb_f(h: int) -> np.ndarray:
    return np.array([((h >> 16) & 255) / 255.0, ((h >> 8) & 255) / 255.0, (h & 255) / 255.0], dtype=np.float32)


def compute_ship_uv(co, face_normal, surf_kind: str = "paint", emit: int = 0, rgb=(1.0, 1.0, 1.0)):
    """Clean orthographic UV mapping with a dedicated right-edge swatch column (u in [0.955, 0.995])
    for emissive LEDs/plasma/nav strobes and dark recesses so glowing undersides (like AG pads)
    NEVER overwrite dorsal wing panels!
    Main hull maps cleanly into u in [0.015, 0.935]:
      - Top / dorsal faces (normal.z >= 0.44): v in [0.52, 0.98]
      - Side / flank faces (|normal.z| < 0.44): v in [0.02, 0.48]
      - Ventral / underside non-glow faces (normal.z <= -0.44): dedicated carbon/hull underbelly swatch!"""
    if surf_kind == "glow" or emit > 4:
        # Pick a clean vertical band inside u in [0.962, 0.990] based on dominant LED color
        r, g, b = rgb
        if r > 0.7 and g < 0.4 and b < 0.4:
            vc = 0.10  # port red nav
        elif g > 0.75 and r < 0.4 and b > 0.45 and b < 0.75:
            vc = 0.26  # starboard green nav
        elif r > 0.8 and g > 0.5 and b < 0.4:
            vc = 0.42  # amber telemetry/brake
        elif r > 0.85 and g > 0.85 and b > 0.85:
            vc = 0.58  # crisp white marker
        elif b > 0.85 and g > 0.75:
            vc = 0.74  # cyan/plasma ion glow
        else:
            vc = 0.88  # fallback bright accent
        return 0.976, vc

    if surf_kind == "recess":
        return 0.976, 0.02

    # Non-glow underside faces sample a clean dark carbon/structural underbelly swatch so they
    # never collide with dorsal wing decals or panel graphics!
    if face_normal.z <= -0.44:
        ux = 0.015 + max(0.0, min(1.0, (co.x - (-1.22)) / 2.58)) * 0.915
        ty = max(0.0, min(1.0, (co.y - (-0.66)) / 1.32))
        # Map cleanly onto the lower side-zone dark margin or reuse top-zone without overwriting!
        # Wait: returning top-zone coords works cleanly when we exclude ventral faces from rasterizing
        # over dorsal pixels, OR even better: dedicate a tiny dark carbon patch at u in [0.955, 0.995], v ~ 0.95!
        return 0.962 + (ux % 0.028), 0.94 + (ty * 0.04)

    u = 0.015 + max(0.0, min(1.0, (co.x - (-1.22)) / 2.58)) * 0.915
    if face_normal.z >= 0.44:
        ty = max(0.0, min(1.0, (co.y - (-0.66)) / 1.32))
        v = 0.52 + ty * 0.46
    else:
        tz = max(0.0, min(1.0, (co.z - (-0.02)) / 0.34))
        v = 0.02 + tz * 0.46
    return u, v


def _rasterize_triangles(tris_uv, size=TEX_SIZE):
    """Vectorized rasterizer of UV triangles into base_rgb, kind_id, gloss, emit arrays.
    Row 0 corresponds to v=1.0 (top of PNG); row size-1 corresponds to v=0.0 (bottom of PNG)."""
    rgb = np.zeros((size, size, 3), dtype=np.float32)
    kind = np.zeros((size, size), dtype=np.uint8)
    gloss = np.zeros((size, size), dtype=np.float32)
    emit = np.zeros((size, size), dtype=np.float32)
    depth_prio = np.full((size, size), -1e9, dtype=np.float32)

    # Draw lower-priority undersides/recesses first, higher-Z / outer visible faces on top!
    for tri in tris_uv:
        (u0, v0), (u1, v1), (u2, v2), col, k_id, g_val, e_val, prio = tri
        x0, y0 = u0 * (size - 1), (1.0 - v0) * (size - 1)
        x1, y1 = u1 * (size - 1), (1.0 - v1) * (size - 1)
        x2, y2 = u2 * (size - 1), (1.0 - v2) * (size - 1)

        min_x = max(0, int(math.floor(min(x0, x1, x2))) - 1)
        max_x = min(size - 1, int(math.ceil(max(x0, x1, x2))) + 1)
        min_y = max(0, int(math.floor(min(y0, y1, y2))) - 1)
        max_y = min(size - 1, int(math.ceil(max(y0, y1, y2))) + 1)
        if min_x > max_x or min_y > max_y:
            continue

        area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0)
        if abs(area) < 1e-4:
            continue

        xs = np.arange(min_x, max_x + 1, dtype=np.float32) + 0.5
        ys = np.arange(min_y, max_y + 1, dtype=np.float32) + 0.5
        gx, gy = np.meshgrid(xs, ys)

        w0 = (x1 - gx) * (y2 - gy) - (x2 - gx) * (y1 - gy)
        w1 = (x2 - gx) * (y0 - gy) - (x0 - gx) * (y2 - gy)
        w2 = (x0 - gx) * (y1 - gy) - (x1 - gx) * (y0 - gy)

        eps = -0.35 * abs(area) / max(1.0, math.hypot(max_x - min_x + 1, max_y - min_y + 1))
        if area > 0:
            inside = (w0 >= eps) & (w1 >= eps) & (w2 >= eps)
        else:
            inside = (w0 <= -eps) & (w1 <= -eps) & (w2 <= -eps)

        sub_prio = depth_prio[min_y:max_y + 1, min_x:max_x + 1]
        mask = inside & (prio >= sub_prio)
        if not np.any(mask):
            continue

        sub_prio[mask] = prio
        rgb[min_y:max_y + 1, min_x:max_x + 1][mask] = col
        kind[min_y:max_y + 1, min_x:max_x + 1][mask] = k_id
        gloss[min_y:max_y + 1, min_x:max_x + 1][mask] = g_val
        emit[min_y:max_y + 1, min_x:max_x + 1][mask] = e_val

    return rgb, kind, gloss, emit


def _dilate_gutters(rgb, kind, gloss, emit, steps=5):
    """Expand valid island pixels outward by `steps` pixels so mipmaps never bleed black seams."""
    for _ in range(steps):
        empty = kind == KIND_EMPTY
        if not np.any(empty):
            break
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            shifted_k = np.roll(np.roll(kind, dy, axis=0), dx, axis=1)
            fill = empty & (shifted_k != KIND_EMPTY)
            if np.any(fill):
                rgb[fill] = np.roll(np.roll(rgb, dy, axis=0), dx, axis=1)[fill]
                kind[fill] = shifted_k[fill]
                gloss[fill] = np.roll(np.roll(gloss, dy, axis=0), dx, axis=1)[fill]
                emit[fill] = np.roll(np.roll(emit, dy, axis=0), dx, axis=1)[fill]
                empty = kind == KIND_EMPTY


def _stamp_number(rgb, mask_valid, text: str, cx: int, cy: int, scale: int, color: np.ndarray, rotate_90=False):
    """Stamp crisp geometric aerospace racing numbers onto painted bodywork pixels."""
    H, W = rgb.shape[:2]
    # Render string into small boolean grid
    glyphs = [DIGITS_5X7[ch] for ch in text if ch in DIGITS_5X7]
    if not glyphs:
        return
    gw = len(glyphs) * 6 - 1
    gh = 7
    grid = np.zeros((gh, gw), dtype=bool)
    for idx, g in enumerate(glyphs):
        ox = idx * 6
        for r, row in enumerate(g):
            for c, bit in enumerate(row):
                if bit == "1":
                    grid[r, ox + c] = True
    if rotate_90:
        grid = np.rot90(grid, k=1)
    # Upsample cleanly
    big = np.repeat(np.repeat(grid, scale, axis=0), scale, axis=1)
    bh, bw = big.shape
    y0 = cy - bh // 2
    x0 = cx - bw // 2
    for dy in range(bh):
        yy = y0 + dy
        if yy < 0 or yy >= H:
            continue
        for dx in range(bw):
            xx = x0 + dx
            if 0 <= xx < W and big[dy, dx] and mask_valid[yy, xx]:
                rgb[yy, xx] = rgb[yy, xx] * 0.14 + color * 0.86


def bake_ship_texture(tris_uv, livery: dict, size: int = TEX_SIZE) -> np.ndarray:
    """Bake a crisp 512x512 RGBA8 aerospace livery & micro-detail texture.
    Returns uint8 array shaped (size, size, 4) with row 0 = top of image (v=1)."""
    rgb, kind, gloss, emit = _rasterize_triangles(tris_uv, size=size)
    _dilate_gutters(rgb, kind, gloss, emit, steps=6)

    # Coordinate grids (y=0 is top -> v=1.0; y=size-1 is bottom -> v=0.0)
    yy, xx = np.mgrid[0:size, 0:size]
    u = xx / float(size - 1)
    v = 1.0 - yy / float(size - 1)
    top_zone = v >= 0.50
    side_zone = ~top_zone

    # Deterministic micro-noise for tactile metallic flake & brushed metal anisotropy
    seed = livery.get("seed", 17)
    rng = np.random.default_rng(seed)
    fine_noise = rng.uniform(-1.0, 1.0, (size, size)).astype(np.float32)
    # Horizontal brushed-metal streaks (along ship length X / u)
    row_streaks = rng.uniform(-1.0, 1.0, (size, 32)).astype(np.float32)
    brushed = np.repeat(row_streaks, size // 32, axis=1) * 0.65 + fine_noise * 0.35

    # 1. Surface micro-materials per kind
    # 1a. Woven 2x2 twill carbon fiber
    m_carbon = kind == KIND_CARBON
    if np.any(m_carbon):
        twill = (((xx // 2) + (yy // 2)) & 3)
        weave = np.where((twill == 0) | (twill == 1), 1.18, 0.80).astype(np.float32)
        cross = np.where((((xx // 2) - (yy // 2)) & 3) == 0, 1.08, 0.94).astype(np.float32)
        pat = weave * cross
        rgb[m_carbon] *= pat[m_carbon, None]
        gloss[m_carbon] = np.clip(0.32 + 0.14 * (pat[m_carbon] - 0.85), 0.18, 0.52)

    # 1b. Brushed titanium / aluminum / gunmetal
    m_metal = (kind == KIND_TITANIUM) | (kind == KIND_GUNMETAL)
    if np.any(m_metal):
        streak = (1.0 + brushed * 0.085).astype(np.float32)
        rgb[m_metal] *= streak[m_metal, None]
        gloss[m_metal] = np.clip(gloss[m_metal] + brushed[m_metal] * 0.06, 0.45, 0.90)

    # 1c. Heat-blued exhaust titanium shroud gradient (oxidizes toward rear u -> 0.03)
    m_heat = kind == KIND_HEAT
    if np.any(m_heat):
        # Rear exhaust tips live around u in [0.02, 0.16]
        t_rear = np.clip((0.18 - u) / 0.14, 0.0, 1.0)
        straw = np.array([0.62, 0.50, 0.34], dtype=np.float32)
        violet_blue = np.array([0.28, 0.36, 0.60], dtype=np.float32)
        scorch = np.array([0.14, 0.14, 0.18], dtype=np.float32)
        h_col = np.where(
            t_rear[:, :, None] < 0.45,
            rgb * (1.0 - t_rear[:, :, None] / 0.45) + straw * (t_rear[:, :, None] / 0.45),
            np.where(
                t_rear[:, :, None] < 0.82,
                straw * (1.0 - (t_rear[:, :, None] - 0.45) / 0.37) + violet_blue * ((t_rear[:, :, None] - 0.45) / 0.37),
                violet_blue * (1.0 - (t_rear[:, :, None] - 0.82) / 0.18) + scorch * ((t_rear[:, :, None] - 0.82) / 0.18),
            ),
        )
        rgb[m_heat] = h_col[m_heat] * (1.0 + brushed[m_heat, None] * 0.09)

    # 1d. Copper radiator louver micro-ribs
    m_copper = kind == KIND_COPPER
    if np.any(m_copper):
        ribs = np.where((xx % 4) < 2, 1.15, 0.58).astype(np.float32)
        rgb[m_copper] *= ribs[m_copper, None]

    # 1e. Smoked mirror fighter canopy glass (smooth dark gradient + structural canopy frame lines)
    m_glass = kind == KIND_GLASS
    if np.any(m_glass):
        # Subtle cockpit visor glint gradient from rear dark obsidian to forward cyan-slate mirror
        g_grad = np.clip((u - 0.38) / 0.28, 0.0, 1.0)
        g_tint = np.stack([
            0.035 + 0.045 * g_grad,
            0.055 + 0.095 * g_grad,
            0.085 + 0.145 * g_grad,
        ], axis=-1)
        rgb[m_glass] = g_tint[m_glass]
        gloss[m_glass] = 0.98
        # Crisp metallic canopy bow divider ribs at u ~ 0.50 and u ~ 0.58
        bow = ((np.abs(xx - int(0.505 * size)) <= 1) | (np.abs(xx - int(0.595 * size)) <= 1)) & m_glass
        rgb[bow] = np.array([0.16, 0.19, 0.24], dtype=np.float32)
        gloss[bow] = 0.55

    # 1f. Painted composite clear-coat metallic micro-flake + subtle longitudinal shading
    m_paint = (kind == KIND_PAINT) | (kind == KIND_ACCENT)
    if np.any(m_paint):
        # Subtle longitudinal tone shift (crisp highlight toward mid-spine, slightly richer rear)
        spine_lift = 1.0 + 0.06 * np.exp(-((v - 0.75) * 8.0) ** 2) * top_zone
        flake = 1.0 + fine_noise * 0.022
        rgb[m_paint] *= (spine_lift * flake)[m_paint, None]

    # 2. Team Motorsport Livery Graphics (applied cleanly onto painted bodywork only!)
    stripe_col = hex_rgb_f(livery["stripe_hex"])
    accent_col = hex_rgb_f(livery["accent_hex"])
    num_col = hex_rgb_f(livery["num_hex"])
    style = livery.get("style", "chevron")
    paint_top = m_paint & top_zone
    paint_side = m_paint & side_zone

    # Symmetric lateral distance from centerline in Top zone (center is v = 0.75)
    lat = np.abs(v - 0.75)

    if style == "chevron":
        # Forward-swept twin motorsport chevrons + thin pinstripe flanking centerline
        band1 = np.abs((u - 0.58) + lat * 1.15) < 0.022
        band2 = np.abs((u - 0.50) + lat * 1.15) < 0.010
        pin = (lat > 0.032) & (lat < 0.042) & (u > 0.25) & (u < 0.88)
        m1 = paint_top & (band1 | pin)
        m2 = paint_top & band2
        rgb[m1] = rgb[m1] * 0.18 + stripe_col * 0.82
        rgb[m2] = rgb[m2] * 0.18 + accent_col * 0.82
    elif style == "twin_stripe":
        # Classic endurance Le Mans dual longitudinal stripes with outer micro-pinstripe
        s1 = (lat > 0.016) & (lat < 0.034) & (u > 0.14) & (u < 0.92)
        s2 = (lat > 0.145) & (lat < 0.162) & (u > 0.18) & (u < 0.84)
        m1 = paint_top & s1
        m2 = paint_top & s2
        rgb[m1] = rgb[m1] * 0.15 + stripe_col * 0.85
        rgb[m2] = rgb[m2] * 0.18 + accent_col * 0.82
    elif style == "slash":
        # Diagonal Wipeout cyber-slash across wings & rear cowlings
        diag1 = np.abs((u - 0.36) - lat * 0.90) < 0.024
        diag2 = np.abs((u - 0.29) - lat * 0.90) < 0.009
        m1 = paint_top & diag1
        m2 = paint_top & diag2
        rgb[m1] = rgb[m1] * 0.16 + stripe_col * 0.84
        rgb[m2] = rgb[m2] * 0.18 + accent_col * 0.82
    elif style == "stealth":
        # Geometric angular stealth splitter bars & technical contrast blocks
        blk = (lat > 0.055) & (lat < 0.095) & (u > 0.22) & (u < 0.44)
        trim = np.abs((u - 0.72) + lat * 1.45) < 0.014
        m1 = paint_top & blk
        m2 = paint_top & trim
        rgb[m1] = rgb[m1] * 0.25 + stripe_col * 0.75
        rgb[m2] = rgb[m2] * 0.18 + accent_col * 0.82

    # Crisp horizontal speed-line livery accent along side flanks
    side_line = paint_side & (v > 0.135) & (v < 0.165) & (u > 0.16) & (u < 0.86)
    side_pin = paint_side & (v > 0.178) & (v < 0.188) & (u > 0.22) & (u < 0.80)
    rgb[side_line] = rgb[side_line] * 0.20 + stripe_col * 0.80
    rgb[side_pin] = rgb[side_pin] * 0.20 + accent_col * 0.80

    # Side intake warning hazard chevrons (yellow/amber diagonal caution ticks around u ~ 0.44..0.52)
    warn_box = (paint_side | ((kind == KIND_TITANIUM) & side_zone)) & (u > 0.44) & (u < 0.50) & (v > 0.11) & (v < 0.15)
    warn_stripes = warn_box & ((((xx + yy) // 3) & 1) == 0)
    rgb[warn_stripes] = np.array([0.92, 0.66, 0.14], dtype=np.float32)

    # 3. Precision Aerospace Panel Seams, Access Hatches & Flush Rivets!
    panel_target = m_paint | m_metal | m_carbon
    seam = np.zeros((size, size), dtype=bool)
    bevel = np.zeros((size, size), dtype=bool)

    # Transverse structural bulkhead seams along ship X
    for xu in (0.17, 0.27, 0.38, 0.52, 0.66, 0.78, 0.88):
        px = int(xu * (size - 1))
        seam[:, px] = True
        if px + 1 < size:
            bevel[:, px + 1] = True

    # Longitudinal stringer & wing-root panel seams in Top zone (symmetric!)
    for dlat in (0.045, 0.095, 0.155, 0.215):
        for sgn in (-1.0, 1.0):
            py = int((1.0 - (0.75 + sgn * dlat)) * (size - 1))
            if 2 <= py < size // 2 - 2:
                seam[py, 64:470] = True
                bevel[py - 1, 64:470] = True

    # Longitudinal fuselage seam in Side zone
    for sv in (0.115, 0.195, 0.275):
        py = int((1.0 - sv) * (size - 1))
        if size // 2 + 2 <= py < size - 2:
            seam[py, 50:470] = True
            bevel[py - 1, 50:470] = True

    # Apply subtle dark recessed panel grooves + adjacent bright bevel catch-light!
    s_mask = seam & panel_target
    b_mask = bevel & panel_target & (~seam)
    rgb[s_mask] *= 0.48
    gloss[s_mask] *= 0.25
    rgb[b_mask] = np.clip(rgb[b_mask] * 1.15 + 0.025, 0.0, 1.0)
    gloss[b_mask] = np.clip(gloss[b_mask] + 0.10, 0.0, 0.94)

    # Micro flush rivets at bulkhead/stringer intersections
    rivets = np.zeros((size, size), dtype=bool)
    for xu in (0.17, 0.27, 0.38, 0.52, 0.66, 0.78):
        px = int(xu * (size - 1))
        for dlat in (0.045, 0.095, 0.155):
            for sgn in (-1.0, 1.0):
                py = int((1.0 - (0.75 + sgn * dlat)) * (size - 1))
                for ox, oy in ((-4, -3), (4, -3), (-4, 3), (4, 3)):
                    rx, ry = px + ox, py + oy
                    if 0 <= rx < size and 0 <= ry < size:
                        rivets[ry, rx] = True
    r_mask = rivets & (m_paint | m_metal)
    rgb[r_mask] *= 0.58

    # Subtle aerodynamic soot / airflow weathering aft of rear bulkheads
    soot = np.exp(-((u - 0.15) / 0.09) ** 2) * (u < 0.22) * (0.16 * (0.5 + 0.5 * brushed))
    m_soot = panel_target & (kind != KIND_HEAT)
    rgb[m_soot] *= (1.0 - soot[m_soot, None])

    # 4. Crisp Team Racing Numbers ("01".."08") & Technical Stencil Marks
    num_str = livery["num"]
    valid_decal = (m_paint | (kind == KIND_TITANIUM)) & (~m_glass) & (~m_copper)
    # Top nose deck / mid-wing racing number (placed cleanly on both port & starboard or center nose)
    num_pos = livery.get("num_top_uv", (0.72, 0.75))
    _stamp_number(
        rgb, valid_decal & top_zone, num_str,
        int(num_pos[0] * (size - 1)),
        int((1.0 - num_pos[1]) * (size - 1)),
        scale=2, color=num_col, rotate_90=True,
    )
    # Mirror wing number on wide wings if requested
    if "num_wing_uv" in livery:
        wu, wlat = livery["num_wing_uv"]
        for sgn in (-1.0, 1.0):
            _stamp_number(
                rgb, valid_decal & top_zone, num_str,
                int(wu * (size - 1)),
                int((1.0 - (0.75 + sgn * wlat)) * (size - 1)),
                scale=2, color=num_col, rotate_90=True,
            )
    # Side flank racing number
    _stamp_number(
        rgb, valid_decal & side_zone, num_str,
        int(0.35 * (size - 1)),
        int((1.0 - 0.175) * (size - 1)),
        scale=2, color=num_col, rotate_90=False,
    )

    # Subtle technical "NO STEP" dashed hatch rectangles on rear top deck
    for sgn in (-1.0, 1.0):
        yc = int((1.0 - (0.75 + sgn * 0.125)) * (size - 1))
        x_a, x_b = int(0.24 * size), int(0.32 * size)
        for rx in range(x_a, x_b, 3):
            for ry in (yc - 5, yc + 5):
                if 0 <= ry < size and valid_decal[ry, rx] and top_zone[ry, rx]:
                    rgb[ry, rx] = rgb[ry, rx] * 0.35 + accent_col * 0.65

    # 5. Paint dedicated right-edge swatch column (u >= 0.952) cleanly for pure LEDs, recess, and underbelly
    swatch_x0 = int(0.952 * size)
    # Dark recess at v in [0.00, 0.05] (bottom rows)
    def paint_swatch(v_lo, v_hi, col_rgb, g_val, e_val, k_val):
        y_hi = size - 1 - int(v_lo * (size - 1))
        y_lo = size - 1 - int(v_hi * (size - 1))
        y_lo, y_hi = max(0, min(y_lo, y_hi)), min(size - 1, max(y_lo, y_hi))
        rgb[y_lo:y_hi + 1, swatch_x0:] = np.array(col_rgb, dtype=np.float32)
        gloss[y_lo:y_hi + 1, swatch_x0:] = g_val
        emit[y_lo:y_hi + 1, swatch_x0:] = e_val
        kind[y_lo:y_hi + 1, swatch_x0:] = k_val

    paint_swatch(0.00, 0.05, (0.04, 0.05, 0.07), 0.08, 0.0, KIND_RECESS)
    paint_swatch(0.06, 0.16, (0.95, 0.22, 0.20), 1.0, 0.95, KIND_GLOW)   # port red nav
    paint_swatch(0.20, 0.32, (0.22, 0.94, 0.58), 1.0, 0.95, KIND_GLOW)   # starboard green nav
    paint_swatch(0.36, 0.48, (0.98, 0.66, 0.22), 1.0, 0.90, KIND_GLOW)   # amber brake/telemetry
    paint_swatch(0.52, 0.64, (0.94, 0.97, 1.00), 1.0, 0.92, KIND_GLOW)   # crisp white marker
    paint_swatch(0.68, 0.80, (0.34, 0.88, 1.00), 1.0, 0.96, KIND_GLOW)   # plasma / cyan AG glow
    paint_swatch(0.84, 0.92, (0.45, 0.92, 1.00), 1.0, 0.92, KIND_GLOW)   # fallback bright glow
    paint_swatch(0.93, 1.00, (0.12, 0.14, 0.18), 0.35, 0.0, KIND_CARBON) # dark carbon underbelly

    # 6. Pack final RGBA8:
    #    RGB = baked surface color
    #    A   = material code: [0..216] -> glossiness (0..1), [235..255] -> emissive!
    alpha_f = np.where(
        emit > 0.15,
        0.92 + np.clip(emit, 0.0, 1.0) * 0.08,
        np.clip(gloss, 0.0, 1.0) * 0.84,
    )
    m_emit = kind == KIND_GLOW
    if np.any(m_emit):
        alpha_f[m_emit] = 0.94 + np.clip(emit[m_emit], 0.0, 1.0) * 0.06

    out = np.empty((size, size, 4), dtype=np.uint8)
    out[:, :, :3] = np.clip(rgb * 255.0 + 0.5, 0, 255).astype(np.uint8)
    out[:, :, 3] = np.clip(alpha_f * 255.0 + 0.5, 0, 255).astype(np.uint8)
    return out
