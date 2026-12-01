//! 4x4 matrices for placing things in 3D, column-major like GLSL.

use std::ops::Mul;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]);

    pub fn translation(x: f32, y: f32, z: f32) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[12..15].copy_from_slice(&[x, y, z]);
        m
    }

    pub fn scale(factor: f32) -> Mat4 {
        let f = factor;
        Mat4([f, 0., 0., 0., 0., f, 0., 0., 0., 0., f, 0., 0., 0., 0., 1.])
    }

    /// Turns `angle` radians around the x axis; positive turns +y toward +z.
    pub fn rotation_x(angle: f32) -> Mat4 {
        let (s, c) = angle.sin_cos();
        Mat4([1., 0., 0., 0., 0., c, s, 0., 0., -s, c, 0., 0., 0., 0., 1.])
    }

    /// Turns `angle` radians around the y axis; positive turns +z toward +x.
    pub fn rotation_y(angle: f32) -> Mat4 {
        let (s, c) = angle.sin_cos();
        Mat4([c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., 0., 0., 0., 1.])
    }

    /// Maps the box from (left, bottom, -near) to (right, top, -far) onto the screen, without
    /// perspective. The camera looks down -z.
    pub fn orthographic(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Mat4 {
        let (w, h, d) = (right - left, top - bottom, far - near);
        Mat4([
            2. / w, 0., 0., 0.,
            0., 2. / h, 0., 0.,
            0., 0., -2. / d, 0.,
            -(right + left) / w, -(top + bottom) / h, -(far + near) / d, 1.,
        ])
    }

    /// A camera lens like Three.js's PerspectiveCamera: `fov` is the vertical field of view in
    /// radians and `aspect` is width over height. The camera looks down -z.
    pub fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let f = 1. / (fov / 2.).tan();
        let d = near - far;
        Mat4([
            f / aspect, 0., 0., 0.,
            0., f, 0., 0.,
            0., 0., (far + near) / d, -1.,
            0., 0., 2. * far * near / d, 0.,
        ])
    }

    /// Moves the world so a camera at `eye` looks at `target` down -z, with `up` pointing up.
    pub fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> Mat4 {
        let forward = normalize(std::array::from_fn(|i| target[i] - eye[i]));
        let right = normalize(cross(forward, up));
        let up = cross(right, forward);
        let dot = |a: [f32; 3]| a[0] * eye[0] + a[1] * eye[1] + a[2] * eye[2];
        Mat4([
            right[0], up[0], -forward[0], 0.,
            right[1], up[1], -forward[1], 0.,
            right[2], up[2], -forward[2], 0.,
            -dot(right), -dot(up), dot(forward), 1.,
        ])
    }

    /// Applies the matrix to a point, dividing by w.
    pub fn transform(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let m = &self.0;
        let row = |r: usize| m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r];
        let w = row(3);
        [row(0) / w, row(1) / w, row(2) / w]
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|x| x / length)
}

/// `a * b` applies `b` first, then `a`, as in GLSL.
impl Mul for Mat4 {
    type Output = Mat4;

    fn mul(self, other: Mat4) -> Mat4 {
        let (a, b) = (&self.0, &other.0);
        Mat4(std::array::from_fn(|i| {
            let (column, row) = (i / 4, i % 4);
            (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum()
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn the_right_hand_matrix_applies_first() {
        let point = [1., 0., 0.];
        assert!(close((Mat4::translation(5., 0., 0.) * Mat4::scale(2.)).transform(point), [7., 0., 0.]));
        assert!(close((Mat4::scale(2.) * Mat4::translation(5., 0., 0.)).transform(point), [12., 0., 0.]));
    }

    #[test]
    fn rotations_turn_the_right_way() {
        assert!(close(Mat4::rotation_x(FRAC_PI_2).transform([0., 1., 0.]), [0., 0., 1.]));
        assert!(close(Mat4::rotation_y(FRAC_PI_2).transform([0., 0., 1.]), [1., 0., 0.]));
    }

    #[test]
    fn orthographic_maps_the_box_onto_the_screen() {
        let projection = Mat4::orthographic(-4., 4., -2., 2., 1., 9.);
        assert!(close(projection.transform([-4., -2., -1.]), [-1., -1., -1.]));
        assert!(close(projection.transform([4., 2., -9.]), [1., 1., 1.]));
    }

    #[test]
    fn perspective_maps_the_view_cone_onto_the_screen() {
        // A 90 degree field of view reaches as high as the point is deep.
        let projection = Mat4::perspective(FRAC_PI_2, 2., 1., 9.);
        assert!(close(projection.transform([0., 1., -1.]), [0., 1., -1.]));
        assert!(close(projection.transform([18., 0., -9.]), [1., 0., 1.]));
    }

    #[test]
    fn look_at_puts_the_eye_at_the_origin_facing_down_minus_z() {
        let view = Mat4::look_at([0., 0., 0.], [5., 0., 0.], [0., 1., 0.]);
        assert!(close(view.transform([5., 0., 0.]), [0., 0., -5.]));
        assert!(close(view.transform([0., 0., 1.]), [1., 0., 0.]), "+z is on the right when facing +x");
        assert!(close(view.transform([0., 1., 0.]), [0., 1., 0.]));
        let view = Mat4::look_at([1., 2., 3.], [1., 2., 0.], [0., 1., 0.]);
        assert!(close(view.transform([1., 2., 3.]), [0., 0., 0.]));
    }
}
