//! Ready-made shapes.

/// A cube from -0.5 to 0.5 on each axis. Each vertex is position xyz then normal xyz. Faces come
/// in the order +x, -x, +y, -y, +z, -z, four vertices each, wound counter-clockwise from outside
/// so back-face culling works.
pub fn cube() -> (Vec<f32>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(24 * 6);
    let mut indices = Vec::with_capacity(36);
    for axis in 0..3 {
        for sign in [1., -1.] {
            let unit = |a: usize| std::array::from_fn::<f32, 3, _>(|i| if i == a { 1. } else { 0. });
            let (normal, u, v) = (unit(axis).map(|n| n * sign), unit((axis + 1) % 3), unit((axis + 2) % 3));
            let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
            let first = (vertices.len() / 6) as u16;
            for k in 0..4 {
                // Seen from the - side the same corners run clockwise, so walk them backwards.
                let (su, sv) = corners[if sign > 0. { k } else { (4 - k) % 4 }];
                let position: [f32; 3] = std::array::from_fn(|i| (normal[i] + su * u[i] + sv * v[i]) * 0.5);
                vertices.extend(position.into_iter().chain(normal));
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
    (vertices, indices)
}

/// A sphere 1 across, centred on the origin, like Three.js's SphereGeometry: `segments` slices
/// around and `rings` from pole to pole. Vertices are laid out like [`cube`]'s.
pub fn sphere(segments: u16, rings: u16) -> (Vec<f32>, Vec<u16>) {
    use std::f32::consts::{PI, TAU};
    let mut vertices = Vec::new();
    for ring in 0..=rings {
        let down = ring as f32 / rings as f32 * PI;
        for segment in 0..=segments {
            let around = segment as f32 / segments as f32 * TAU;
            let normal = [-around.cos() * down.sin(), down.cos(), around.sin() * down.sin()];
            vertices.extend(normal.map(|n| n * 0.5).into_iter().chain(normal));
        }
    }
    let mut indices = Vec::new();
    let at = |ring: u16, segment: u16| ring * (segments + 1) + segment;
    for ring in 0..rings {
        for segment in 0..segments {
            let (a, b) = (at(ring, segment + 1), at(ring, segment));
            let (c, d) = (at(ring + 1, segment), at(ring + 1, segment + 1));
            // Next to a pole, one triangle of each quad has no area, so leave it out.
            if ring > 0 {
                indices.extend([a, b, d]);
            }
            if ring < rings - 1 {
                indices.extend([b, c, d]);
            }
        }
    }
    (vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_faces_outward(vertices: &[f32], indices: &[u16]) {
        let vertex = |i: u16| &vertices[i as usize * 6..i as usize * 6 + 6];
        for triangle in indices.chunks(3) {
            let [a, b, c] = [vertex(triangle[0]), vertex(triangle[1]), vertex(triangle[2])];
            let (e1, e2): ([f32; 3], [f32; 3]) =
                (std::array::from_fn(|i| b[i] - a[i]), std::array::from_fn(|i| c[i] - a[i]));
            let cross = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            let facing: f32 = (0..3).map(|i| cross[i] * a[3 + i]).sum();
            assert!(facing > 0., "triangle {triangle:?} faces inward");
        }
    }

    #[test]
    fn every_cube_triangle_faces_outward() {
        let (vertices, indices) = cube();
        assert_faces_outward(&vertices, &indices);
        assert_eq!(indices.len(), 36);
    }

    #[test]
    fn a_sphere_has_its_vertices_on_the_surface_and_faces_outward() {
        let (vertices, indices) = sphere(16, 12);
        for vertex in vertices.chunks(6) {
            let length = vertex[..3].iter().map(|p| p * p).sum::<f32>().sqrt();
            assert!((length - 0.5).abs() < 1e-5, "{vertex:?} is off the surface");
            assert!((0..3).all(|i| (vertex[3 + i] - vertex[i] * 2.).abs() < 1e-5), "{vertex:?} has a bent normal");
        }
        assert_faces_outward(&vertices, &indices);
        // 16 x 12 quads, minus the half of each pole quad that collapses to a point.
        assert_eq!(indices.len(), (16 * 12 * 2 - 2 * 16) * 3);
    }
}
