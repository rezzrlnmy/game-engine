use super::shapes3d::{Aabb3D, Ray3D, Shape3D};
use crate::math::Vec3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionInfo3D {
    /// Normal pointing from B toward A (push direction to separate A from B).
    pub normal: Vec3,
    pub depth: f32,
    pub contact_point: Vec3,
}

/// Checks overlap between two 3D shapes placed at `pos_a` and `pos_b`.
pub fn check_collision_3d(
    pos_a: Vec3,
    shape_a: &Shape3D,
    pos_b: Vec3,
    shape_b: &Shape3D,
) -> Option<CollisionInfo3D> {
    match (*shape_a, *shape_b) {
        (Shape3D::Box { half_extents: ha }, Shape3D::Box { half_extents: hb }) => {
            check_box_box(pos_a, ha, pos_b, hb)
        }
        (Shape3D::Sphere { radius: ra }, Shape3D::Sphere { radius: rb }) => {
            check_sphere_sphere(pos_a, ra, pos_b, rb)
        }
        (Shape3D::Sphere { radius }, Shape3D::Box { half_extents }) => {
            check_sphere_box(pos_a, radius, pos_b, half_extents)
        }
        (Shape3D::Box { half_extents }, Shape3D::Sphere { radius }) => {
            check_sphere_box(pos_b, radius, pos_a, half_extents).map(flip_info)
        }
        (Shape3D::Capsule { radius, height }, Shape3D::Box { half_extents }) => {
            check_capsule_box(pos_a, radius, height, pos_b, half_extents)
        }
        (Shape3D::Box { half_extents }, Shape3D::Capsule { radius, height }) => {
            check_capsule_box(pos_b, radius, height, pos_a, half_extents).map(flip_info)
        }
        (Shape3D::Capsule { radius: r, height: h }, Shape3D::Sphere { radius: sr }) => {
            check_capsule_sphere(pos_a, r, h, pos_b, sr)
        }
        (Shape3D::Sphere { radius: sr }, Shape3D::Capsule { radius: r, height: h }) => {
            check_capsule_sphere(pos_b, r, h, pos_a, sr).map(flip_info)
        }
        (
            Shape3D::Capsule {
                radius: ra,
                height: ha,
            },
            Shape3D::Capsule {
                radius: rb,
                height: hb,
            },
        ) => check_capsule_capsule(pos_a, ra, ha, pos_b, rb, hb),
    }
}

#[inline]
fn flip_info(mut info: CollisionInfo3D) -> CollisionInfo3D {
    info.normal = -info.normal;
    info
}

fn check_box_box(pos_a: Vec3, ha: Vec3, pos_b: Vec3, hb: Vec3) -> Option<CollisionInfo3D> {
    let a = Aabb3D::from_center_half_extents(pos_a, ha);
    let b = Aabb3D::from_center_half_extents(pos_b, hb);
    if !a.intersects(&b) {
        return None;
    }

    let dx1 = b.max.x - a.min.x; // push A +X
    let dx2 = a.max.x - b.min.x; // push A -X
    let dy1 = b.max.y - a.min.y; // push A +Y
    let dy2 = a.max.y - b.min.y; // push A -Y
    let dz1 = b.max.z - a.min.z; // push A +Z
    let dz2 = a.max.z - b.min.z; // push A -Z

    let (ox, nx) = if dx1 < dx2 { (dx1, 1.0) } else { (dx2, -1.0) };
    let (oy, ny) = if dy1 < dy2 { (dy1, 1.0) } else { (dy2, -1.0) };
    let (oz, nz) = if dz1 < dz2 { (dz1, 1.0) } else { (dz2, -1.0) };

    let (normal, depth) = if ox <= oy && ox <= oz {
        (Vec3::new(nx, 0.0, 0.0), ox)
    } else if oy <= oz {
        (Vec3::new(0.0, ny, 0.0), oy)
    } else {
        (Vec3::new(0.0, 0.0, nz), oz)
    };

    if depth <= 0.0 {
        return None;
    }

    Some(CollisionInfo3D {
        normal,
        depth,
        contact_point: (pos_a + pos_b) * 0.5,
    })
}

fn check_sphere_sphere(pos_a: Vec3, ra: f32, pos_b: Vec3, rb: f32) -> Option<CollisionInfo3D> {
    let diff = pos_a - pos_b;
    let sum_r = ra + rb;
    let dist_sq = diff.length_squared();
    if dist_sq >= sum_r * sum_r {
        return None;
    }
    let dist = dist_sq.sqrt();
    let normal = if dist > 1e-5 {
        diff / dist
    } else {
        Vec3::UP
    };
    Some(CollisionInfo3D {
        normal,
        depth: sum_r - dist,
        contact_point: pos_b + normal * rb,
    })
}

fn check_sphere_box(
    sphere_pos: Vec3,
    radius: f32,
    box_pos: Vec3,
    half_extents: Vec3,
) -> Option<CollisionInfo3D> {
    let aabb = Aabb3D::from_center_half_extents(box_pos, half_extents);
    let closest = aabb.closest_point(sphere_pos);
    let diff = sphere_pos - closest;
    let dist_sq = diff.length_squared();

    if dist_sq >= radius * radius {
        return None;
    }

    if dist_sq > 1e-8 {
        let dist = dist_sq.sqrt();
        let normal = diff / dist;
        Some(CollisionInfo3D {
            normal,
            depth: radius - dist,
            contact_point: closest,
        })
    } else {
        // Sphere center is inside the AABB: push along minimum face distance
        let dx_pos = aabb.max.x - sphere_pos.x;
        let dx_neg = sphere_pos.x - aabb.min.x;
        let dy_pos = aabb.max.y - sphere_pos.y;
        let dy_neg = sphere_pos.y - aabb.min.y;
        let dz_pos = aabb.max.z - sphere_pos.z;
        let dz_neg = sphere_pos.z - aabb.min.z;

        let candidates = [
            (dx_pos, Vec3::RIGHT),
            (dx_neg, Vec3::LEFT),
            (dy_pos, Vec3::UP),
            (dy_neg, Vec3::DOWN),
            (dz_pos, Vec3::BACK),
            (dz_neg, Vec3::FORWARD),
        ];
        let (min_d, normal) = candidates
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        Some(CollisionInfo3D {
            normal,
            depth: radius + min_d,
            contact_point: sphere_pos,
        })
    }
}

#[inline]
fn capsule_segment_y(pos: Vec3, radius: f32, height: f32) -> (f32, f32) {
    let half_seg = ((height.abs() * 0.5) - radius.abs()).max(0.0);
    (pos.y - half_seg, pos.y + half_seg)
}

fn check_capsule_box(
    cap_pos: Vec3,
    radius: f32,
    height: f32,
    box_pos: Vec3,
    half_extents: Vec3,
) -> Option<CollisionInfo3D> {
    let aabb = Aabb3D::from_center_half_extents(box_pos, half_extents);
    let (seg_min_y, seg_max_y) = capsule_segment_y(cap_pos, radius, height);

    // Closest Y on the capsule's vertical line segment to the AABB's Y interval
    let closest_y = if seg_max_y < aabb.min.y {
        seg_max_y
    } else if seg_min_y > aabb.max.y {
        seg_min_y
    } else {
        // Overlapping in Y: pick the endpoint or clamped center closest to box center
        cap_pos.y.clamp(seg_min_y, seg_max_y)
    };

    let sphere_center = Vec3::new(cap_pos.x, closest_y, cap_pos.z);
    if let Some(info) = check_sphere_box(sphere_center, radius, box_pos, half_extents) {
        return Some(info);
    }

    // Also test top and bottom endpoints explicitly in case box edge sits near an endcap
    let mut best: Option<CollisionInfo3D> = None;
    for y in [seg_min_y, seg_max_y] {
        if let Some(info) = check_sphere_box(Vec3::new(cap_pos.x, y, cap_pos.z), radius, box_pos, half_extents) {
            if best.map(|b| info.depth > b.depth).unwrap_or(true) {
                best = Some(info);
            }
        }
    }
    best
}

fn check_capsule_sphere(
    cap_pos: Vec3,
    radius: f32,
    height: f32,
    sphere_pos: Vec3,
    sphere_radius: f32,
) -> Option<CollisionInfo3D> {
    let (seg_min_y, seg_max_y) = capsule_segment_y(cap_pos, radius, height);
    let closest_y = sphere_pos.y.clamp(seg_min_y, seg_max_y);
    let cap_pt = Vec3::new(cap_pos.x, closest_y, cap_pos.z);
    check_sphere_sphere(cap_pt, radius, sphere_pos, sphere_radius)
}

fn check_capsule_capsule(
    pos_a: Vec3,
    ra: f32,
    ha: f32,
    pos_b: Vec3,
    rb: f32,
    hb: f32,
) -> Option<CollisionInfo3D> {
    let (a_min, a_max) = capsule_segment_y(pos_a, ra, ha);
    let (b_min, b_max) = capsule_segment_y(pos_b, rb, hb);

    let y_a;
    let y_b;
    if a_max < b_min {
        y_a = a_max;
        y_b = b_min;
    } else if b_max < a_min {
        y_a = a_min;
        y_b = b_max;
    } else {
        let overlap_mid = (a_min.max(b_min) + a_max.min(b_max)) * 0.5;
        y_a = overlap_mid;
        y_b = overlap_mid;
    }

    check_sphere_sphere(
        Vec3::new(pos_a.x, y_a, pos_a.z),
        ra,
        Vec3::new(pos_b.x, y_b, pos_b.z),
        rb,
    )
}

/// Raycasts against a slice of `(position, Shape3D)` colliders and returns the closest hit
/// `(index, distance, hit_normal)` within `0.0..=max_dist`.
pub fn raycast_colliders_3d(
    ray: Ray3D,
    max_dist: f32,
    colliders: &[(Vec3, Shape3D)],
) -> Option<(usize, f32, Vec3)> {
    let mut best: Option<(usize, f32, Vec3)> = None;
    let mut best_t = max_dist;

    for (idx, (pos, shape)) in colliders.iter().enumerate() {
        let hit = match *shape {
            Shape3D::Box { half_extents } => {
                let aabb = Aabb3D::from_center_half_extents(*pos, half_extents);
                ray.intersect_aabb(&aabb)
            }
            Shape3D::Sphere { radius } => ray.intersect_sphere(*pos, radius),
            Shape3D::Capsule { radius, height } => {
                let aabb = shape.bounding_aabb(*pos);
                let _ = (radius, height);
                ray.intersect_aabb(&aabb)
            }
        };

        if let Some((t, normal)) = hit {
            if t >= 0.0 && t <= best_t {
                best_t = t;
                best = Some((idx, t, normal));
            }
        }
    }

    best
}
