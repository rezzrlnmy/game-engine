use super::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

/// 3D spatial transform with translation, Y-X-Z Euler rotation (radians), and scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform3D {
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}

impl Default for Transform3D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform3D {
    pub const IDENTITY: Transform3D = Transform3D {
        position: Vec3::ZERO,
        rotation: Vec3::ZERO,
        scale: Vec3::ONE,
    };

    #[inline]
    pub const fn from_prs(position: Vec3, rotation: Vec3, scale: Vec3) -> Self {
        Self {
            position,
            rotation,
            scale,
        }
    }

    #[inline]
    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_trs(self.position, self.rotation, self.scale)
    }

    #[inline]
    pub fn forward(&self) -> Vec3 {
        Mat4::from_euler_yxz(self.rotation)
            .transform_vector(Vec3::FORWARD)
            .normalized()
    }

    #[inline]
    pub fn right(&self) -> Vec3 {
        Mat4::from_euler_yxz(self.rotation)
            .transform_vector(Vec3::RIGHT)
            .normalized()
    }

    #[inline]
    pub fn up(&self) -> Vec3 {
        Mat4::from_euler_yxz(self.rotation)
            .transform_vector(Vec3::UP)
            .normalized()
    }
}
