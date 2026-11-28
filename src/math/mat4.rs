use super::Vec3;
use serde::{Deserialize, Serialize};
use std::ops::Mul;

/// Homogeneous 4D vector.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec4 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    #[inline]
    pub const fn from_vec3(v: Vec3, w: f32) -> Self {
        Self {
            x: v.x,
            y: v.y,
            z: v.z,
            w,
        }
    }

    #[inline]
    pub const fn truncate(self) -> Vec3 {
        Vec3 {
            x: self.x,
            y: self.y,
            z: self.z,
        }
    }

    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w
    }
}

/// Column-major 4x4 transformation matrix (`cols[col][row]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Mat4 {
    pub cols: [[f32; 4]; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 {
        cols: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    #[inline]
    pub const fn from_cols(cols: [[f32; 4]; 4]) -> Self {
        Self { cols }
    }

    #[inline]
    pub fn from_translation(t: Vec3) -> Self {
        Self {
            cols: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [t.x, t.y, t.z, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_scale(s: Vec3) -> Self {
        Self {
            cols: [
                [s.x, 0.0, 0.0, 0.0],
                [0.0, s.y, 0.0, 0.0],
                [0.0, 0.0, s.z, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_rotation_x(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            cols: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, c, s, 0.0],
                [0.0, -s, c, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_rotation_y(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            cols: [
                [c, 0.0, -s, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [s, 0.0, c, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    #[inline]
    pub fn from_rotation_z(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            cols: [
                [c, s, 0.0, 0.0],
                [-s, c, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// Y-X-Z Euler composition (`R_y * R_x * R_z`).
    #[inline]
    pub fn from_euler_yxz(rot_rad: Vec3) -> Self {
        Self::from_rotation_y(rot_rad.y)
            * Self::from_rotation_x(rot_rad.x)
            * Self::from_rotation_z(rot_rad.z)
    }

    /// Standard TRS composition (`T * R_y * R_x * R_z * S`).
    #[inline]
    pub fn from_trs(pos: Vec3, rot_rad: Vec3, scale: Vec3) -> Self {
        Self::from_translation(pos) * Self::from_euler_yxz(rot_rad) * Self::from_scale(scale)
    }

    /// Right-handed look-at view matrix (camera looks along -Z in view space).
    pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let diff = target - eye;
        let f = if diff.length_squared() > 1e-10 {
            diff.normalized()
        } else {
            Vec3::FORWARD
        };
        let mut up_norm = if up.length_squared() > 1e-10 {
            up.normalized()
        } else {
            Vec3::UP
        };
        // Avoid degenerate cross product when looking straight up/down
        if f.dot(up_norm).abs() > 0.9999 {
            up_norm = if f.z.abs() < 0.9 {
                Vec3::BACK
            } else {
                Vec3::RIGHT
            };
        }
        let s = f.cross(up_norm).normalized();
        let u = s.cross(f);

        Self {
            cols: [
                [s.x, u.x, -f.x, 0.0],
                [s.y, u.y, -f.y, 0.0],
                [s.z, u.z, -f.z, 0.0],
                [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
            ],
        }
    }

    /// Right-handed perspective projection mapping view `z in [-near, -far]` to NDC `z in [0.0, 1.0]`.
    pub fn perspective_rh(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y_rad.clamp(0.05, 3.0) * 0.5).tan();
        let safe_aspect = aspect.max(1e-4);
        let safe_near = near.max(1e-4);
        let safe_far = far.max(safe_near + 1e-3);
        let nf = safe_near - safe_far;

        Self {
            cols: [
                [f / safe_aspect, 0.0, 0.0, 0.0],
                [0.0, f, 0.0, 0.0],
                [0.0, 0.0, safe_far / nf, -1.0],
                [0.0, 0.0, (safe_far * safe_near) / nf, 0.0],
            ],
        }
    }

    #[inline]
    pub fn mul_mat4(&self, rhs: &Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                out[c][r] = self.cols[0][r] * rhs.cols[c][0]
                    + self.cols[1][r] * rhs.cols[c][1]
                    + self.cols[2][r] * rhs.cols[c][2]
                    + self.cols[3][r] * rhs.cols[c][3];
            }
        }
        Self { cols: out }
    }

    #[inline]
    pub fn mul_vec4(&self, v: Vec4) -> Vec4 {
        Vec4 {
            x: self.cols[0][0] * v.x
                + self.cols[1][0] * v.y
                + self.cols[2][0] * v.z
                + self.cols[3][0] * v.w,
            y: self.cols[0][1] * v.x
                + self.cols[1][1] * v.y
                + self.cols[2][1] * v.z
                + self.cols[3][1] * v.w,
            z: self.cols[0][2] * v.x
                + self.cols[1][2] * v.y
                + self.cols[2][2] * v.z
                + self.cols[3][2] * v.w,
            w: self.cols[0][3] * v.x
                + self.cols[1][3] * v.y
                + self.cols[2][3] * v.z
                + self.cols[3][3] * v.w,
        }
    }

    #[inline]
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        let r = self.mul_vec4(Vec4::from_vec3(p, 1.0));
        if r.w.abs() > 1e-6 && (r.w - 1.0).abs() > 1e-6 {
            r.truncate() / r.w
        } else {
            r.truncate()
        }
    }

    #[inline]
    pub fn transform_vector(&self, v: Vec3) -> Vec3 {
        Vec3 {
            x: self.cols[0][0] * v.x + self.cols[1][0] * v.y + self.cols[2][0] * v.z,
            y: self.cols[0][1] * v.x + self.cols[1][1] * v.y + self.cols[2][1] * v.z,
            z: self.cols[0][2] * v.x + self.cols[1][2] * v.y + self.cols[2][2] * v.z,
        }
    }

    #[inline]
    pub fn translation(&self) -> Vec3 {
        Vec3::new(self.cols[3][0], self.cols[3][1], self.cols[3][2])
    }

    #[inline]
    pub fn transpose(&self) -> Self {
        let mut cols = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                cols[c][r] = self.cols[r][c];
            }
        }
        Self { cols }
    }

    /// Computes the inverse of the 4x4 matrix, or `None` if singular.
    pub fn inverse(&self) -> Option<Self> {
        let m = &self.cols;
        let a2323 = m[2][2] * m[3][3] - m[3][2] * m[2][3];
        let a1323 = m[1][2] * m[3][3] - m[3][2] * m[1][3];
        let a1223 = m[1][2] * m[2][3] - m[2][2] * m[1][3];
        let a0323 = m[0][2] * m[3][3] - m[3][2] * m[0][3];
        let a0223 = m[0][2] * m[2][3] - m[2][2] * m[0][3];
        let a0123 = m[0][2] * m[1][3] - m[1][2] * m[0][3];
        let a2313 = m[2][1] * m[3][3] - m[3][1] * m[2][3];
        let a1313 = m[1][1] * m[3][3] - m[3][1] * m[1][3];
        let a1213 = m[1][1] * m[2][3] - m[2][1] * m[1][3];
        let a2312 = m[2][1] * m[3][2] - m[3][1] * m[2][2];
        let a1312 = m[1][1] * m[3][2] - m[3][1] * m[1][2];
        let a1212 = m[1][1] * m[2][2] - m[2][1] * m[1][2];
        let a0313 = m[0][1] * m[3][3] - m[3][1] * m[0][3];
        let a0213 = m[0][1] * m[2][3] - m[2][1] * m[0][3];
        let a0312 = m[0][1] * m[3][2] - m[3][1] * m[0][2];
        let a0212 = m[0][1] * m[2][2] - m[2][1] * m[0][2];
        let a0113 = m[0][1] * m[1][3] - m[1][1] * m[0][3];
        let a0112 = m[0][1] * m[1][2] - m[1][1] * m[0][2];

        let det = m[0][0] * (m[1][1] * a2323 - m[2][1] * a1323 + m[3][1] * a1223)
            - m[1][0] * (m[0][1] * a2323 - m[2][1] * a0323 + m[3][1] * a0223)
            + m[2][0] * (m[0][1] * a1323 - m[1][1] * a0323 + m[3][1] * a0123)
            - m[3][0] * (m[0][1] * a1223 - m[1][1] * a0223 + m[2][1] * a0123);

        if det.abs() < 1e-10 {
            return None;
        }
        let inv_det = 1.0 / det;

        Some(Self {
            cols: [
                [
                    inv_det * (m[1][1] * a2323 - m[2][1] * a1323 + m[3][1] * a1223),
                    -inv_det * (m[0][1] * a2323 - m[2][1] * a0323 + m[3][1] * a0223),
                    inv_det * (m[0][1] * a1323 - m[1][1] * a0323 + m[3][1] * a0123),
                    -inv_det * (m[0][1] * a1223 - m[1][1] * a0223 + m[2][1] * a0123),
                ],
                [
                    -inv_det * (m[1][0] * a2323 - m[2][0] * a1323 + m[3][0] * a1223),
                    inv_det * (m[0][0] * a2323 - m[2][0] * a0323 + m[3][0] * a0223),
                    -inv_det * (m[0][0] * a1323 - m[1][0] * a0323 + m[3][0] * a0123),
                    inv_det * (m[0][0] * a1223 - m[1][0] * a0223 + m[2][0] * a0123),
                ],
                [
                    inv_det * (m[1][0] * a2313 - m[2][0] * a1313 + m[3][0] * a1213),
                    -inv_det * (m[0][0] * a2313 - m[2][0] * a0313 + m[3][0] * a0213),
                    inv_det * (m[0][0] * a1313 - m[1][0] * a0313 + m[3][0] * a0113),
                    -inv_det * (m[0][0] * a1213 - m[1][0] * a0213 + m[2][0] * a0113),
                ],
                [
                    -inv_det * (m[1][0] * a2312 - m[2][0] * a1312 + m[3][0] * a1212),
                    inv_det * (m[0][0] * a2312 - m[2][0] * a0312 + m[3][0] * a0212),
                    -inv_det * (m[0][0] * a1312 - m[1][0] * a0312 + m[3][0] * a0112),
                    inv_det * (m[0][0] * a1212 - m[1][0] * a0212 + m[2][0] * a0112),
                ],
            ],
        })
    }

    /// Transforms a surface normal using the inverse-transpose of the upper 3x3 submatrix.
    #[inline]
    pub fn transform_normal(&self, n: Vec3) -> Vec3 {
        let m = &self.cols;
        // Cofactor matrix of upper 3x3 (row-major: cij = cofactor of A[i][j])
        let c00 = m[1][1] * m[2][2] - m[2][1] * m[1][2];
        let c01 = m[2][1] * m[0][2] - m[0][1] * m[2][2];
        let c02 = m[0][1] * m[1][2] - m[1][1] * m[0][2];

        let c10 = m[2][0] * m[1][2] - m[1][0] * m[2][2];
        let c11 = m[0][0] * m[2][2] - m[2][0] * m[0][2];
        let c12 = m[1][0] * m[0][2] - m[0][0] * m[1][2];

        let c20 = m[1][0] * m[2][1] - m[2][0] * m[1][1];
        let c21 = m[2][0] * m[0][1] - m[0][0] * m[2][1];
        let c22 = m[0][0] * m[1][1] - m[1][0] * m[0][1];

        let det = m[0][0] * c00 + m[1][0] * c01 + m[2][0] * c02;
        let sign = if det < 0.0 { -1.0 } else { 1.0 };

        let res = Vec3::new(
            (c00 * n.x + c01 * n.y + c02 * n.z) * sign,
            (c10 * n.x + c11 * n.y + c12 * n.z) * sign,
            (c20 * n.x + c21 * n.y + c22 * n.z) * sign,
        );
        res.normalized()
    }
}

impl Mul for Mat4 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        self.mul_mat4(&rhs)
    }
}
