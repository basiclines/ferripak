//! Minimal, zero-dependency QOI image decoder, QPAK bundle parser, and power-of-two mipmap chain
//! builder for Slipstream 3D textures on VideoCore IV (OpenGL ES 2.0).

pub fn parse_qpak(data: &[u8]) -> Vec<&[u8]> {
    assert!(&data[0..4] == b"QPAK", "invalid QPAK header");
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;
    let mut cur = 6usize;
    let mut blobs = Vec::with_capacity(count);
    for _ in 0..count {
        let len = u32::from_le_bytes(data[cur..cur + 4].try_into().unwrap()) as usize;
        cur += 4;
        blobs.push(&data[cur..cur + len]);
        cur += len;
    }
    blobs
}

/// Decodes a standard QOI image into `(width, height, channels, pixels)`.
pub fn decode_qoi(data: &[u8]) -> (usize, usize, u8, Vec<u8>) {
    assert!(data.len() >= 22 && &data[0..4] == b"qoif", "invalid QOI header");
    let w = u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize;
    let h = u32::from_be_bytes(data[8..12].try_into().unwrap()) as usize;
    let ch = data[12];
    assert!(ch == 3 || ch == 4, "unsupported QOI channels: {ch}");

    let total_px = w * h;
    let mut out = vec![0u8; total_px * ch as usize];
    let mut index = [[0u8; 4]; 64];
    let mut px = [0u8, 0u8, 0u8, 255u8];
    let mut p = 14usize;
    let end = data.len() - 8;
    let mut run = 0usize;

    for i in 0..total_px {
        if run > 0 {
            run -= 1;
        } else if p < end {
            let b1 = data[p];
            p += 1;
            if b1 == 0xFE {
                px[0] = data[p];
                px[1] = data[p + 1];
                px[2] = data[p + 2];
                p += 3;
            } else if b1 == 0xFF {
                px[0] = data[p];
                px[1] = data[p + 1];
                px[2] = data[p + 2];
                px[3] = data[p + 3];
                p += 4;
            } else {
                match b1 & 0xC0 {
                    0x00 => px = index[(b1 & 0x3F) as usize],
                    0x40 => {
                        px[0] = px[0].wrapping_add(((b1 >> 4) & 3).wrapping_sub(2));
                        px[1] = px[1].wrapping_add(((b1 >> 2) & 3).wrapping_sub(2));
                        px[2] = px[2].wrapping_add((b1 & 3).wrapping_sub(2));
                    }
                    0x80 => {
                        let b2 = data[p];
                        p += 1;
                        let vg = (b1 & 0x3F).wrapping_sub(32);
                        px[0] = px[0].wrapping_add(vg.wrapping_add(((b2 >> 4) & 0x0F).wrapping_sub(8)));
                        px[1] = px[1].wrapping_add(vg);
                        px[2] = px[2].wrapping_add(vg.wrapping_add((b2 & 0x0F).wrapping_sub(8)));
                    }
                    0xC0 => {
                        run = (b1 & 0x3F) as usize;
                    }
                    _ => unreachable!(),
                }
            }
            let hash = (px[0] as usize * 3
                + px[1] as usize * 5
                + px[2] as usize * 7
                + px[3] as usize * 11)
                & 63;
            index[hash] = px;
        }

        let dst = i * ch as usize;
        out[dst] = px[0];
        out[dst + 1] = px[1];
        out[dst + 2] = px[2];
        if ch == 4 {
            out[dst + 3] = px[3];
        }
    }
    (w, h, ch, out)
}

/// Builds a consecutive full mipmap chain for a power-of-two `ch`-channel (3 or 4) image so
/// raylib's `LoadTextureFromImage` uploads all levels for hardware trilinear filtering on VC4.
pub fn build_mipmaps(mut w: usize, mut h: usize, ch: usize, level0: &[u8]) -> (Vec<u8>, i32) {
    let mut chain = Vec::with_capacity(level0.len() * 4 / 3 + 16);
    chain.extend_from_slice(level0);
    let mut prev_start = 0usize;
    let mut levels = 1i32;

    while w > 1 || h > 1 {
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        let next_start = chain.len();
        chain.resize(next_start + nw * nh * ch, 0);
        for y in 0..nh {
            let sy0 = (y * 2).min(h - 1);
            let sy1 = (y * 2 + 1).min(h - 1);
            for x in 0..nw {
                let sx0 = (x * 2).min(w - 1);
                let sx1 = (x * 2 + 1).min(w - 1);
                let i00 = prev_start + (sy0 * w + sx0) * ch;
                let i10 = prev_start + (sy0 * w + sx1) * ch;
                let i01 = prev_start + (sy1 * w + sx0) * ch;
                let i11 = prev_start + (sy1 * w + sx1) * ch;
                let dst = next_start + (y * nw + x) * ch;
                for c in 0..ch {
                    let sum = chain[i00 + c] as u32
                        + chain[i10 + c] as u32
                        + chain[i01 + c] as u32
                        + chain[i11 + c] as u32
                        + 2;
                    chain[dst + c] = (sum >> 2) as u8;
                }
            }
        }
        prev_start = next_start;
        w = nw;
        h = nh;
        levels += 1;
    }
    (chain, levels)
}
