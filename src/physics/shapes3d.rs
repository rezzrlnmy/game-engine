use crate::math::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb3D {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb3D {
    #[inline]
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self {
            min: min.min(max),
            max: min.max(max),
        }
    }

    #[inline]
    pub fn from_center_half_extents(center: Vec3, half_extents: Vec3) -> Self {
        let he = half_extents.abs();
        Self {
            min: center - he,
            max: center + he,
        }
    }

    #[inline]
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    #[inline]
    pub fn half_extents(&self) -> Vec3 {
        (self.max - self.min) * 0.5
    }

    #[inline]
    pub fn translated(&self, offset: Vec3) -> Self {
        Self {
            min: self.min + offset,
            max: self.max + offset,
        }
    }

    #[inline]
    pub fn contains_point(&self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }

    #[inline]
    pub fn intersects(&self, other: &Aabb3D) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
            && self.min.z <= other.max.z
            && self.max.z >= other.min.z
    }

    #[inline]
    pub fn closest_point(&self, p: Vec3) -> Vec3 {
        p.clamp(self.min, self.max)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ray3D {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray3D {
    #[inline]
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalized(),
        }
    }

    #[inline]
    pub fn point_at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }

    /// Slab ray-AABB intersection. Returns `Some((t, normal))` for closest non-negative hit.
    pub fn intersect_aabb(&self, aabb: &Aabb3D) -> Option<(f32, Vec3)> {
        let mut tmin = 0.0f32;
        let mut tmax = f32::INFINITY;
        let mut hit_normal = Vec3::ZERO;

        let axes = [
            (self.origin.x, self.direction.x, aabb.min.x, aabb.max.x, Vec3::RIGHT),
            (self.origin.y, self.direction.y, aabb.min.y, aabb.max.y, Vec3::UP),
            (self.origin.z, self.direction.z, aabb.min.z, aabb.max.z, Vec3::BACK),
        ];

        for (orig, dir, bmin, bmax, axis_vec) in axes {
            if dir.abs() < 1e-7 {
                if orig < bmin || orig > bmax {
                    return None;
                }
            } else {
                let inv_d = 1.0 / dir;
                let mut t1 = (bmin - orig) * inv_d;
                let mut t2 = (bmax - orig) * inv_d;
                let mut n = -axis_vec;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                    n = axis_vec;
                }
                if t1 > tmin {
                    tmin = t1;
                    hit_normal = n;
                }
                if t2 < tmax {
                    tmax = t2;
                }
                if tmin > tmax {
                    return None;
                }
            }
        }

        if hit_normal == Vec3::ZERO {
            // Origin inside AABB: return normal pointing opposite ray direction
            hit_normal = -self.direction;
        }
        Some((tmin, hit_normal))
    }

    /// Ray-sphere intersection. Returns `Some((t, normal))` for closest hit `t >= 0`.
    pub fn intersect_sphere(&self, center: Vec3, radius: f32) -> Option<(f32, Vec3)> {
        let oc = self.origin - center;
        let a = self.direction.length_squared();
        if a < 1e-8 {
            return None;
        }
        let b = oc.dot(self.direction);
        let c = oc.length_squared() - radius * radius;
        let disc = b * b - a * c;
        if disc < 0.0 {
            return None;
        }
        let sqrt_disc = disc.sqrt();
        let mut t = (-b - sqrt_disc) / a;
        if t < 0.0 {
            t = (-b + sqrt_disc) / a;
            if t < 0.0 {
                return None;
            }
        }
        let hit_pt = self.point_at(t);
        let normal = (hit_pt - center).normalized();
        Some((t, normal))
    }

    /// Ray-plane intersection. Returns `Some(t)` if hit in front of ray (`t >= 0`).
    pub fn intersect_plane(&self, plane_point: Vec3, plane_normal: Vec3) -> Option<f32> {
        let denom = self.direction.dot(plane_normal);
        if denom.abs() < 1e-6 {
            return None;
        }
        let t = (plane_point - self.origin).dot(plane_normal) / denom;
        if t >= 0.0 {
            Some(t)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Shape3D {
    Box { half_extents: Vec3 },
    Sphere { radius: f32 },
    Capsule { radius: f32, height: f32 },
}

impl Default for Shape3D {
    fn default() -> Self {
        Shape3D::Box {
            half_extents: Vec3::splat(0.5),
        }
    }
}

impl Shape3D {
    pub fn bounding_aabb(&self, pos: Vec3) -> Aabb3D {
        match *self {
            Shape3D::Box { half_extents } => Aabb3D::from_center_half_extents(pos, half_extents),
            Shape3D::Sphere { radius } => {
                Aabb3D::from_center_half_extents(pos, Vec3::splat(radius.abs()))
            }
            Shape3D::Capsule { radius, height } => {
                let r = radius.abs();
                let half_y = (height.abs() * 0.5).max(r);
                Aabb3D::from_center_half_extents(pos, Vec3::new(r, half_y, r))
            }
        }
    }
}
