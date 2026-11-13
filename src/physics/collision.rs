use super::shapes::Shape2D;
use crate::math::{Rect2, Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionInfo {
    pub collider_pos: Vec2,
    pub normal: Vec2,
    pub depth: f32,
}

pub fn check_collision(
    pos_a: Vec2,
    shape_a: &Shape2D,
    pos_b: Vec2,
    shape_b: &Shape2D,
) -> Option<CollisionInfo> {
    match (shape_a, shape_b) {
        (Shape2D::Rect(r_a), Shape2D::Rect(r_b)) => {
            let world_a = Rect2::new(pos_a + r_a.position, r_a.size);
            let world_b = Rect2::new(pos_b + r_b.position, r_b.size);

            if let Some((normal, depth)) = world_a.collision_normal_and_depth(&world_b) {
                Some(CollisionInfo {
                    collider_pos: pos_b,
                    normal,
                    depth,
                })
            } else {
                None
            }
        }
        (Shape2D::Circle { radius: r_a }, Shape2D::Circle { radius: r_b }) => {
            let diff = pos_b - pos_a;
            let dist_sq = diff.length_squared();
            let sum_r = r_a + r_b;

            if dist_sq < sum_r * sum_r {
                let dist = dist_sq.sqrt();
                let normal = if dist > 1e-5 {
                    (diff / dist).neg_or_zero()
                } else {
                    Vec2::UP
                };
                Some(CollisionInfo {
                    collider_pos: pos_b,
                    normal,
                    depth: sum_r - dist,
                })
            } else {
                None
            }
        }
        (Shape2D::Rect(r_a), Shape2D::Circle { radius }) => {
            check_rect_circle(pos_a, r_a, pos_b, *radius)
        }
        (Shape2D::Circle { radius }, Shape2D::Rect(r_b)) => {
            if let Some(mut info) = check_rect_circle(pos_b, r_b, pos_a, *radius) {
                info.normal = -info.normal;
                Some(info)
            } else {
                None
            }
        }
    }
}

trait NegOrZero {
    fn neg_or_zero(self) -> Self;
}

impl NegOrZero for Vec2 {
    fn neg_or_zero(self) -> Self {
        -self
    }
}

fn check_rect_circle(
    rect_pos: Vec2,
    rect: &Rect2,
    circle_pos: Vec2,
    radius: f32,
) -> Option<CollisionInfo> {
    let world_rect = Rect2::new(rect_pos + rect.position, rect.size);

    // Find closest point on rect to circle center
    let closest_x = circle_pos
        .x
        .clamp(world_rect.position.x, world_rect.position.x + world_rect.size.x);
    let closest_y = circle_pos
        .y
        .clamp(world_rect.position.y, world_rect.position.y + world_rect.size.y);

    let closest = Vec2::new(closest_x, closest_y);
    let diff = circle_pos - closest;
    let dist_sq = diff.length_squared();

    if dist_sq < radius * radius {
        let dist = dist_sq.sqrt();
        let normal = if dist > 1e-5 {
            -diff / dist
        } else {
            Vec2::UP
        };
        Some(CollisionInfo {
            collider_pos: circle_pos,
            normal,
            depth: radius - dist,
        })
    } else {
        None
    }
}
