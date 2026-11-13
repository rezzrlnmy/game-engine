use super::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    pub origin: Vec2,
    pub rotation: f32, // in radians
    pub scale: Vec2,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform2D {
    pub const IDENTITY: Transform2D = Transform2D {
        origin: Vec2::ZERO,
        rotation: 0.0,
        scale: Vec2::ONE,
    };

    #[inline]
    pub fn from_position(origin: Vec2) -> Self {
        Self {
            origin,
            rotation: 0.0,
            scale: Vec2::ONE,
        }
    }

    #[inline]
    pub fn from_prs(origin: Vec2, rotation: f32, scale: Vec2) -> Self {
        Self {
            origin,
            rotation,
            scale,
        }
    }

    /// Transforms a point from local coordinate space to global/parent space
    #[inline]
    pub fn xform(&self, local_point: Vec2) -> Vec2 {
        let scaled = Vec2::new(local_point.x * self.scale.x, local_point.y * self.scale.y);
        let rotated = scaled.rotated(self.rotation);
        rotated + self.origin
    }

    /// Transforms a point from global/parent space into local space
    #[inline]
    pub fn xform_inv(&self, global_point: Vec2) -> Vec2 {
        let translated = global_point - self.origin;
        let unrotated = translated.rotated(-self.rotation);
        Vec2::new(
            if self.scale.x != 0.0 { unrotated.x / self.scale.x } else { 0.0 },
            if self.scale.y != 0.0 { unrotated.y / self.scale.y } else { 0.0 },
        )
    }

    /// Combines parent transform with child transform (parent * child)
    #[inline]
    pub fn combine(&self, child: &Self) -> Self {
        let child_origin_in_parent = self.xform(child.origin);
        Self {
            origin: child_origin_in_parent,
            rotation: self.rotation + child.rotation,
            scale: Vec2::new(self.scale.x * child.scale.x, self.scale.y * child.scale.y),
        }
    }
}
