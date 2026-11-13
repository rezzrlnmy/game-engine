use super::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect2 {
    pub position: Vec2,
    pub size: Vec2,
}

impl Rect2 {
    pub const ZERO: Rect2 = Rect2 {
        position: Vec2::ZERO,
        size: Vec2::ZERO,
    };

    #[inline]
    pub const fn new(position: Vec2, size: Vec2) -> Self {
        Self { position, size }
    }

    #[inline]
    pub const fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            position: Vec2::new(x, y),
            size: Vec2::new(w, h),
        }
    }

    #[inline]
    pub fn end(&self) -> Vec2 {
        self.position + self.size
    }

    #[inline]
    pub fn center(&self) -> Vec2 {
        self.position + self.size * 0.5
    }

    #[inline]
    pub fn contains_point(&self, point: Vec2) -> bool {
        point.x >= self.position.x
            && point.x <= self.position.x + self.size.x
            && point.y >= self.position.y
            && point.y <= self.position.y + self.size.y
    }

    #[inline]
    pub fn intersects(&self, other: &Self) -> bool {
        self.position.x < other.position.x + other.size.x
            && self.position.x + self.size.x > other.position.x
            && self.position.y < other.position.y + other.size.y
            && self.position.y + self.size.y > other.position.y
    }

    /// Calculates minimum translation vector to separate self from other
    pub fn collision_normal_and_depth(&self, other: &Self) -> Option<(Vec2, f32)> {
        if !self.intersects(other) {
            return None;
        }

        let left = (other.position.x + other.size.x) - self.position.x;
        let right = (self.position.x + self.size.x) - other.position.x;
        let top = (other.position.y + other.size.y) - self.position.y;
        let bottom = (self.position.y + self.size.y) - other.position.y;

        let min_x = if left < right { (-left, left) } else { (right, right) };
        let min_y = if top < bottom { (-top, top) } else { (bottom, bottom) };

        if min_x.1 < min_y.1 {
            let normal = if min_x.0 > 0.0 { Vec2::LEFT } else { Vec2::RIGHT };
            Some((normal, min_x.1))
        } else {
            let normal = if min_y.0 > 0.0 { Vec2::UP } else { Vec2::DOWN };
            Some((normal, min_y.1))
        }
    }
}
