"""Packs all Blender-modeled Slipstream 3D meshes (8 ships + 17 world/hangar assets) into SL32
`assets/models.bin`, packs the 8 baked 512x512 RGBA ship liveries into QOI `assets/ship_textures.bin`,
and synthesizes 6 crisp seamless procedural world/VFX textures into QOI `assets/materials.bin`."""

import json
import math
import struct
import sys
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent


def encode_qoi(rgba_or_rgb: np.ndarray) -> bytes:
    """Standard QOI encoder for HxWx3 (RGB) or HxWx4 (RGBA) uint8 arrays."""
    h, w, ch = rgba_or_rgb.shape
    assert ch in (3, 4)
    out = bytearray()
    out.extend(b"qoif")
    out.extend(struct.pack(">IIBB", w, h, ch, 0))
    index = [(0, 0, 0, 0)] * 64
    pr, pg, pb, pa = 0, 0, 0, 255
    run = 0
    flat = rgba_or_rgb.reshape(-1, ch).tolist()
    last = len(flat) - 1

    for i, px in enumerate(flat):
        if ch == 4:
            r, g, b, a = px
        else:
            r, g, b = px
            a = 255

        if r == pr and g == pg and b == pb and a == pa:
            run += 1
            if run == 62 or i == last:
                out.append(0xC0 | (run - 1))
                run = 0
            continue

        if run > 0:
            out.append(0xC0 | (run - 1))
            run = 0

        idx_pos = (r * 3 + g * 5 + b * 7 + a * 11) & 63
        if index[idx_pos] == (r, g, b, a):
            out.append(idx_pos)
        else:
            index[idx_pos] = (r, g, b, a)
            if a == pa:
                vr = ((r - pr) + 128) % 256 - 128
                vg = ((g - pg) + 128) % 256 - 128
                vb = ((b - pb) + 128) % 256 - 128
                vg_r = vr - vg
                vg_b = vb - vg
                if -2 <= vr <= 1 and -2 <= vg <= 1 and -2 <= vb <= 1:
                    out.append(0x40 | ((vr + 2) << 4) | ((vg + 2) << 2) | (vb + 2))
                elif -32 <= vg <= 31 and -8 <= vg_r <= 7 and -8 <= vg_b <= 7:
                    out.append(0x80 | (vg + 32))
                    out.append(((vg_r + 8) << 4) | (vg_b + 8))
                else:
                    out.append(0xFE)
                    out.append(r)
                    out.append(g)
                    out.append(b)
            else:
                out.append(0xFF)
                out.append(r)
                out.append(g)
                out.append(b)
                out.append(a)
        pr, pg, pb, pa = r, g, b, a

    out.extend(b"\x00\x00\x00\x00\x00\x00\x00\x01")
    return bytes(out)


def write_qoi_bundle(filepath: Path, blobs: list[bytes]):
    buf = bytearray()
    buf.extend(b"QPAK")
    buf.extend(struct.pack("<H", len(blobs)))
    for b in blobs:
        buf.extend(struct.pack("<I", len(b)))
        buf.extend(b)
    filepath.write_bytes(buf)
    print(f"Wrote {filepath}: {len(blobs)} textures, {len(buf):,} bytes")


def write_sl32_bundle(filepath: str, meshes: list):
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
            buf.extend(struct.pack("<3f3bB2H4B", *v))
        for idx in indices:
            buf.extend(struct.pack("<H", idx))
        total_verts += len(verts)
        total_tris += len(indices) // 3
    with open(filepath, "wb") as f:
        f.write(buf)
    print(f"Wrote {filepath}: {len(meshes)} meshes, {total_verts} verts, {total_tris} tris, {len(buf):,} bytes")


def tileable_fbm(size: int, seed: int, freqs=(4, 8, 16, 32, 64), weights=(0.35, 0.25, 0.20, 0.12, 0.08)) -> np.ndarray:
    """Periodic 2D fractal noise in [0, 1] with guaranteed seamless wrapping."""
    rng = np.random.default_rng(seed)
    acc = np.zeros((size, size), dtype=np.float32)
    yy, xx = np.mgrid[0:size, 0:size]
    for freq, wt in zip(freqs, weights):
        grid = rng.uniform(0.0, 1.0, (freq, freq)).astype(np.float32)
        fx = (xx / size) * freq
        fy = (yy / size) * freq
        x0 = np.floor(fx).astype(np.int32) % freq
        y0 = np.floor(fy).astype(np.int32) % freq
        x1 = (x0 + 1) % freq
        y1 = (y0 + 1) % freq
        tx = fx - np.floor(fx)
        ty = fy - np.floor(fy)
        tx = tx * tx * (3.0 - 2.0 * tx)
        ty = ty * ty * (3.0 - 2.0 * ty)
        c00 = grid[y0, x0]
        c10 = grid[y0, x1]
        c01 = grid[y1, x0]
        c11 = grid[y1, x1]
        v = (c00 * (1 - tx) + c10 * tx) * (1 - ty) + (c01 * (1 - tx) + c11 * tx) * ty
        acc += v * wt
    return np.clip(acc / sum(weights), 0.0, 1.0)


def gen_asphalt(size=256) -> np.ndarray:
    """Motorsport mag-lev composite tarmac: fine dark aggregate, subtle twin racing grooves,
    recessed expansion joints, and brushed metal strip accents."""
    n1 = tileable_fbm(size, 101, freqs=(4, 16, 64, 128), weights=(0.15, 0.20, 0.35, 0.30))
    n2 = tileable_fbm(size, 102, freqs=(8, 32, 128), weights=(0.25, 0.35, 0.40))
    yy, xx = np.mgrid[0:size, 0:size]
    u = xx / float(size)
    # Subtle longitudinal racing line streaks (u = across lane, v = along track)
    streak = 0.90 + 0.14 * np.sin(u * math.tau * 2.0) ** 2
    base = (0.28 + 0.22 * n1 + 0.08 * n2) * streak
    # Crisp subtle transverse composite deck seams every 128px
    seam = (yy == 0) | (yy == 128)
    bevel = (yy == 1) | (yy == 129)
    # Subtle longitudinal panel joints at x = 0, 128
    lseam = (xx == 0) | (xx == 128)
    base = np.where(seam, base * 0.50, base)
    base = np.where(bevel, np.clip(base * 1.18, 0.0, 1.0), base)
    base = np.where(lseam, base * 0.72, base)
    # Slight cool slate tint so tarmac looks like high-tech Wipeout composite, not muddy gray
    rgb = np.stack([base * 0.92, base * 0.98, base * 1.08], axis=-1)
    return np.clip(rgb * 255.0, 0, 255).astype(np.uint8)


def gen_titanium(size=256) -> np.ndarray:
    """Brushed aerospace structural titanium panels with recessed seams & rivets."""
    n = tileable_fbm(size, 202, freqs=(4, 16, 64), weights=(0.35, 0.35, 0.30))
    rng = np.random.default_rng(203)
    brush = np.repeat(rng.uniform(-0.07, 0.07, (size, 16)).astype(np.float32), size // 16, axis=1)
    yy, xx = np.mgrid[0:size, 0:size]
    base = np.clip(0.60 + (n - 0.5) * 0.18 + brush, 0.0, 1.0)
    # Panel grid (2x4 aerospace armor plates)
    h_seam = (yy % 64) == 0
    h_bev = (yy % 64) == 1
    v_seam = (xx % 128) == 0
    v_bev = (xx % 128) == 1
    base = np.where(h_seam | v_seam, base * 0.46, base)
    base = np.where((h_bev | v_bev) & ~(h_seam | v_seam), np.clip(base * 1.20, 0.0, 1.0), base)
    # Corner rivets
    riv = ((yy % 64 == 5) | (yy % 64 == 59)) & ((xx % 128 == 6) | (xx % 128 == 122))
    base = np.where(riv, base * 0.52, base)
    rgb = np.stack([base * 0.92, base * 0.98, base * 1.06], axis=-1)
    return np.clip(rgb * 255.0, 0, 255).astype(np.uint8)


def gen_sandstone(size=256) -> np.ndarray:
    """Stratified weathered red canyon sandstone."""
    n = tileable_fbm(size, 303, freqs=(4, 8, 24, 64), weights=(0.35, 0.25, 0.22, 0.18))
    yy, _ = np.mgrid[0:size, 0:size]
    strata = 0.5 + 0.5 * np.sin((yy / size) * math.tau * 6.0 + n * 4.5)
    v = 0.42 + 0.32 * strata + 0.26 * n
    rgb = np.stack([v * 1.05, v * 0.72, v * 0.54], axis=-1)
    return np.clip(rgb * 255.0, 0, 255).astype(np.uint8)


def gen_sand(size=256) -> np.ndarray:
    """Wind-rippled desert dunes with soft ridge highlights."""
    n = tileable_fbm(size, 404, freqs=(4, 12, 32, 64), weights=(0.35, 0.30, 0.20, 0.15))
    yy, xx = np.mgrid[0:size, 0:size]
    ripple = 0.5 + 0.5 * np.sin(((xx * 0.7 + yy * 0.3) / size) * math.tau * 8.0 + n * 3.2)
    v = 0.58 + 0.24 * ripple + 0.18 * n
    rgb = np.stack([v * 1.04, v * 0.92, v * 0.76], axis=-1)
    return np.clip(rgb * 255.0, 0, 255).astype(np.uint8)


def gen_ocean(size=256) -> np.ndarray:
    """Deep realistic coastal Atlantic ocean water with organic multi-octave swells and subtle
    sunlit crest ripples (no artificial repeating pool stripes!)."""
    n1 = tileable_fbm(size, 505, freqs=(4, 8, 16, 32), weights=(0.35, 0.30, 0.22, 0.13))
    n2 = tileable_fbm(size, 506, freqs=(8, 16, 32, 64), weights=(0.25, 0.30, 0.25, 0.20))
    n3 = tileable_fbm(size, 507, freqs=(16, 32, 64), weights=(0.35, 0.35, 0.30))
    yy, xx = np.mgrid[0:size, 0:size]
    u = xx / float(size)
    v = yy / float(size)
    swell = 0.5 + 0.5 * np.sin((u * 2.0 + v * 1.0) * math.tau + n1 * 5.2)
    chop = np.clip(n2 * 0.65 + n3 * 0.35, 0.0, 1.0)
    crest = np.power(np.clip(swell * 0.45 + chop * 0.55, 0.0, 1.0), 2.4)
    foam = np.power(np.clip(chop * swell, 0.0, 1.0), 6.0)
    # Rich dark Atlantic sapphire-teal troughs -> subtle marine teal crests -> crisp micro-glints
    r = 0.05 + 0.09 * crest + 0.26 * foam
    g = 0.19 + 0.18 * crest + 0.30 * foam
    b = 0.30 + 0.22 * crest + 0.28 * foam
    rgb = np.stack([r, g, b], axis=-1)
    return np.clip(rgb * 255.0, 0, 255).astype(np.uint8)


def gen_shadow_glow(size=128) -> np.ndarray:
    """Smooth radial soft-shadow (R), tight anti-grav emitter halo (G), broad glow (B), alpha (A)."""
    yy, xx = np.mgrid[0:size, 0:size]
    # Elliptical ship footprint: slightly elongated along X (u) vs lateral Z (v)
    dx = (xx / (size - 1.0)) * 2.0 - 1.0
    dy = (yy / (size - 1.0)) * 2.0 - 1.0
    r = np.sqrt(dx * dx + dy * dy)
    shadow = np.exp(-3.4 * r * r) * np.clip(1.0 - r, 0.0, 1.0)
    ring = np.exp(-24.0 * (r - 0.52) ** 2) * 0.75 + np.exp(-6.5 * r * r) * 0.55
    glow = np.exp(-2.8 * r * r) * np.clip(1.0 - r * 0.95, 0.0, 1.0)
    out = np.zeros((size, size, 4), dtype=np.uint8)
    out[:, :, 0] = np.clip(shadow * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 1] = np.clip(ring * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 2] = np.clip(glow * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 3] = np.clip(np.maximum(shadow, glow) * 255.0, 0, 255).astype(np.uint8)
    return out


def main():
    tmp = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/slipstream_blender")
    ships = json.loads((tmp / "ships.json").read_text())
    assets = json.loads((tmp / "world_assets.json").read_text())
    out_dir = ROOT / "assets"
    out_dir.mkdir(parents=True, exist_ok=True)
    write_sl32_bundle(str(out_dir / "models.bin"), ships + assets)

    # Pack 8 baked 512x512 RGBA ship livery textures via lossless QOI!
    tex_dir = tmp / "ship_tex"
    ship_qois = []
    for s in ships:
        img = Image.open(tex_dir / f"{s['name']}.png").convert("RGBA")
        q = encode_qoi(np.array(img, dtype=np.uint8))
        ship_qois.append(q)
        print(f"  ship_tex {s['name']}: {len(q):,} bytes QOI")
    write_qoi_bundle(out_dir / "ship_textures.bin", ship_qois)

    # Pack 6 crisp procedural world & VFX textures (asphalt, sandstone, sand, titanium, ocean, shadow_glow)
    world_imgs = [
        ("asphalt", gen_asphalt(256)),
        ("sandstone", gen_sandstone(256)),
        ("sand", gen_sand(256)),
        ("titanium", gen_titanium(256)),
        ("ocean", gen_ocean(256)),
        ("shadow_glow", gen_shadow_glow(128)),
    ]
    world_qois = []
    for name, arr in world_imgs:
        q = encode_qoi(arr)
        world_qois.append(q)
        print(f"  world_tex {name}: {arr.shape[1]}x{arr.shape[0]}x{arr.shape[2]} -> {len(q):,} bytes QOI")
    write_qoi_bundle(out_dir / "materials.bin", world_qois)


if __name__ == "__main__":
    main()
