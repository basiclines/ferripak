"""Bake Slipstream's original Playbit artwork into compact GPU textures for Ferripak.

Reads ship cutouts/heightmaps and the four-material atlas from playbit-demo/assets/
and emits power-of-two raw textures ready for OpenGL ES 2.0 upload with zero runtime decoding:
  - ships_color.bin  : 256x256 RGBA8 (2x4 grid of 128x64 ship textures)
  - ships_height.bin : 256x256 RGB8  (R=lower/24, G=upper/24, B=alpha)
  - materials.bin    : 4 x 128x128 RGB8 seamless tiles (asphalt, sandstone, sand, titanium)
"""

from pathlib import Path
from PIL import Image

HERE = Path(__file__).resolve().parent
PLAYBIT = Path("/Users/basiclines/Developer/playbit-demo/assets")

CELL_W, CELL_H = 128, 64
ATLAS_W, ATLAS_H = CELL_W * 2, CELL_H * 4
MAT_SIZE = 128


def make_seamless(image: Image.Image) -> Image.Image:
    size = image.width
    for axis in (0, 1):
        pixels = image.load()
        source = [pixels[x, y] for y in range(size) for x in range(size)]
        result = source.copy()
        margin = max(8, size // 12)
        for y in range(size):
            for x in range(size):
                pos = (x, y)[axis]
                edge = min(pos, size - 1 - pos)
                if edge >= margin:
                    continue
                other = (size - 1 - x, y) if axis == 0 else (x, size - 1 - y)
                a, b = source[y * size + x], source[other[1] * size + other[0]]
                blend = 0.5 * (1.0 - edge / margin) ** 2
                result[y * size + x] = tuple(round(v + (w - v) * blend) for v, w in zip(a, b))
        image.putdata(result)
    return image


def bake_ships():
    color_atlas = Image.new("RGBA", (ATLAS_W, ATLAS_H), (0, 0, 0, 0))
    height_atlas = Image.new("RGB", (ATLAS_W, ATLAS_H), (0, 0, 0))

    # Original fleet.bin stores 8 ships of 256x112x6 (r, g, b, a, lower, upper).
    fleet = (PLAYBIT / "ships" / "fleet.bin").read_bytes()
    src_w, src_h = 256, 112
    assert len(fleet) == 8 * src_w * src_h * 6

    for ship in range(8):
        base = ship * src_w * src_h * 6
        c_img = Image.new("RGBA", (src_w, src_h))
        h_img = Image.new("RGB", (src_w, src_h))
        cpix, hpix = c_img.load(), h_img.load()
        for y in range(src_h):
            for x in range(src_w):
                i = base + (y * src_w + x) * 6
                r, g, b, a, lo, hi = fleet[i : i + 6]
                cpix[x, y] = (r, g, b, a)
                # Store lower & upper slice normalized into 0..255 (24 slices -> *10 fits 0..240 cleanly).
                hpix[x, y] = (min(255, round(lo * 255 / 24)), min(255, round(hi * 255 / 24)), a)

        # Preserve 256:112 aspect inside 128x56 centered in 128x64 cell.
        c_small = c_img.resize((128, 56), Image.Resampling.LANCZOS)
        h_small = h_img.resize((128, 56), Image.Resampling.NEAREST)

        col, row = ship % 2, ship // 2
        ox, oy = col * CELL_W, row * CELL_H + 4
        color_atlas.paste(c_small, (ox, oy))
        height_atlas.paste(h_small, (ox, oy))

    (HERE / "ships_color.bin").write_bytes(color_atlas.tobytes())
    (HERE / "ships_height.bin").write_bytes(height_atlas.tobytes())
    print(f"Baked ships_color.bin ({ATLAS_W}x{ATLAS_H} RGBA) and ships_height.bin ({ATLAS_W}x{ATLAS_H} RGB)")


def bake_materials():
    atlas = Image.open(PLAYBIT / "materials" / "source.png").convert("RGB")
    half_x, half_y = atlas.width // 2, atlas.height // 2
    out = bytearray()
    for index, name in enumerate(("asphalt", "sandstone", "sand", "titanium")):
        x, y = (index % 2) * half_x, (index // 2) * half_y
        tile = atlas.crop((x, y, x + half_x, y + half_y)).resize(
            (MAT_SIZE, MAT_SIZE), Image.Resampling.LANCZOS
        )
        tile = make_seamless(tile)
        out.extend(tile.tobytes())
        print(f"Baked material {name}: {MAT_SIZE}x{MAT_SIZE} RGB")
    (HERE / "materials.bin").write_bytes(out)
    print(f"materials.bin: {len(out):,} bytes")


if __name__ == "__main__":
    bake_ships()
    bake_materials()
