use super::{check_collision_3d, Shape3D};
use crate::math::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RigidBody3D {
    pub position: Vec3,
    pub velocity: Vec3,
    pub rotation: Vec3,
    pub angular_velocity: Vec3,
    pub half_extents: Vec3,
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub gravity_scale: f32,
    pub is_grounded: bool,
    pub sleeping: bool,
    pub sleep_timer: f32,
    pub active: bool,
}

impl RigidBody3D {
    pub fn new_box(position: Vec3, half_extents: Vec3, mass: f32) -> Self {
        Self {
            position,
            velocity: Vec3::ZERO,
            rotation: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            half_extents: half_extents.abs().max(Vec3::splat(0.05)),
            mass: mass.max(0.1),
            restitution: 0.24,
            friction: 0.62,
            linear_damping: 0.35,
            angular_damping: 1.8,
            gravity_scale: 1.0,
            is_grounded: false,
            sleeping: false,
            sleep_timer: 0.0,
            active: true,
        }
    }

    #[inline]
    pub fn shape(&self) -> Shape3D {
        Shape3D::Box {
            half_extents: self.half_extents,
        }
    }

    #[inline]
    pub fn wake(&mut self) {
        self.sleeping = false;
        self.sleep_timer = 0.0;
    }

    /// Applies a linear + rotational impulse at `contact_point_world`.
    pub fn apply_impulse(&mut self, impulse: Vec3, contact_point_world: Vec3) {
        self.wake();
        let inv_m = 1.0 / self.mass.max(0.1);
        self.velocity += impulse * inv_m;
        let r = contact_point_world - self.position;
        let avg_extent = (self.half_extents.x + self.half_extents.y + self.half_extents.z) / 3.0;
        let inertia = (self.mass * avg_extent * avg_extent * 0.66).max(0.05);
        self.angular_velocity += r.cross(impulse) / inertia;
    }

    /// Applies radial shockwave impulse from `center` within `radius`.
    pub fn apply_explosion(&mut self, center: Vec3, radius: f32, force: f32, upward_lift: f32) {
        let diff = self.position - center;
        let dist = diff.length();
        if dist >= radius.max(0.01) {
            return;
        }
        let atten = 1.0 - (dist / radius).clamp(0.0, 1.0);
        let dir = if dist > 1e-4 { diff / dist } else { Vec3::UP };
        let impulse = (dir * force + Vec3::UP * upward_lift) * atten;
        let hit_pt = self.position - dir * (self.half_extents.length() * 0.45);
        self.apply_impulse(impulse, hit_pt);
    }
}

/// Steps rigid-body dynamics, static obstacle contacts, body-to-body collisions, and auto-sleep.
pub fn step_rigid_bodies_3d(
    bodies: &mut [RigidBody3D],
    static_colliders: &[(Vec3, Shape3D)],
    dt: f32,
    gravity: f32,
) {
    if dt <= 0.0 || bodies.is_empty() {
        return;
    }
    let substeps = 2;
    let sub_dt = dt / substeps as f32;

    for _ in 0..substeps {
        // 1. Integrate forces & solve static contacts
        for b in bodies.iter_mut() {
            if !b.active || b.sleeping {
                continue;
            }
            b.is_grounded = false;
            b.velocity.y -= gravity * b.gravity_scale * sub_dt;
            let lin_damp = (1.0 - b.linear_damping * sub_dt).clamp(0.0, 1.0);
            let ang_damp = (1.0 - b.angular_damping * sub_dt).clamp(0.0, 1.0);
            b.velocity *= lin_damp;
            b.angular_velocity *= ang_damp;

            b.position += b.velocity * sub_dt;
            b.rotation += b.angular_velocity * sub_dt;

            let shape = b.shape();
            for (obs_pos, obs_shape) in static_colliders {
                if let Some(col) = check_collision_3d(b.position, &shape, *obs_pos, obs_shape) {
                    b.position += col.normal * col.depth;

                    let vn = b.velocity.dot(col.normal);
                    if vn < 0.0 {
                        let e = if -vn > 1.35 { b.restitution } else { 0.0 };
                        b.velocity -= col.normal * (vn * (1.0 + e));

                        // Tangential friction
                        let vt = b.velocity - col.normal * b.velocity.dot(col.normal);
                        let fric = (b.friction * 10.0 * sub_dt).clamp(0.0, 0.85);
                        b.velocity -= vt * fric;

                        if col.normal.y > 0.6 {
                            b.is_grounded = true;
                            // Dampen wobble on flat ground
                            b.angular_velocity *= (1.0 - 8.0 * sub_dt).max(0.0);
                            b.rotation.x *= (1.0 - 6.0 * sub_dt).max(0.0);
                            b.rotation.z *= (1.0 - 6.0 * sub_dt).max(0.0);
                        } else if vt.length_squared() > 0.2 {
                            // Subtle impact spin when scraping walls
                            b.angular_velocity += col.normal.cross(vt) * (0.25 * sub_dt);
                        }
                    }
                }
            }
        }

        // 2. Body-vs-Body dynamic impulses & separation
        let n = bodies.len();
        for i in 0..n {
            if !bodies[i].active {
                continue;
            }
            for j in (i + 1)..n {
                if !bodies[j].active {
                    continue;
                }
                if bodies[i].sleeping && bodies[j].sleeping {
                    continue;
                }

                let pos_a = bodies[i].position;
                let shape_a = bodies[i].shape();
                let pos_b = bodies[j].position;
                let shape_b = bodies[j].shape();

                if let Some(col) = check_collision_3d(pos_a, &shape_a, pos_b, &shape_b) {
                    let inv_ma = 1.0 / bodies[i].mass.max(0.1);
                    let inv_mb = 1.0 / bodies[j].mass.max(0.1);
                    let inv_sum = inv_ma + inv_mb;

                    bodies[i].position += col.normal * (col.depth * (inv_ma / inv_sum));
                    bodies[j].position -= col.normal * (col.depth * (inv_mb / inv_sum));

                    let rv = bodies[i].velocity - bodies[j].velocity;
                    let vn = rv.dot(col.normal);
                    if vn.abs() > 0.28 || col.depth > 0.015 {
                        bodies[i].wake();
                        bodies[j].wake();
                    }
                    if col.normal.y > 0.65 {
                        bodies[i].is_grounded = true;
                    } else if col.normal.y < -0.65 {
                        bodies[j].is_grounded = true;
                    }

                    if vn < 0.0 {
                        let e = if -vn > 1.2 {
                            bodies[i].restitution.min(bodies[j].restitution)
                        } else {
                            0.0
                        };
                        let j_imp = -(1.0 + e) * vn / inv_sum;
                        let impulse = col.normal * j_imp;
                        bodies[i].velocity += impulse * inv_ma;
                        bodies[j].velocity -= impulse * inv_mb;

                        // Off-center torque nudge
                        let contact = col.contact_point;
                        let ra = contact - bodies[i].position;
                        let rb = contact - bodies[j].position;
                        bodies[i].angular_velocity += ra.cross(impulse) * (0.25 * inv_ma);
                        bodies[j].angular_velocity -= rb.cross(impulse) * (0.25 * inv_mb);

                        // Pairwise friction
                        let rv_after = bodies[i].velocity - bodies[j].velocity;
                        let vt = rv_after - col.normal * rv_after.dot(col.normal);
                        let vt_len = vt.length();
                        if vt_len > 1e-4 {
                            let mu = (bodies[i].friction + bodies[j].friction) * 0.5;
                            let jt = (-vt_len / inv_sum).clamp(-j_imp.abs() * mu, j_imp.abs() * mu);
                            let fric_imp = (vt / vt_len) * jt;
                            bodies[i].velocity += fric_imp * inv_ma;
                            bodies[j].velocity -= fric_imp * inv_mb;
                        }
                    }
                }
            }
        }
    }

    // 3. Sleep check after substeps
    for b in bodies.iter_mut() {
        if !b.active || b.sleeping {
            continue;
        }
        if b.is_grounded
            && b.velocity.length_squared() < 0.025
            && b.angular_velocity.length_squared() < 0.04
        {
            b.sleep_timer += dt;
            if b.sleep_timer >= 0.45 {
                b.velocity = Vec3::ZERO;
                b.angular_velocity = Vec3::ZERO;
                b.sleeping = true;
            }
        } else {
            b.sleep_timer = 0.0;
        }
    }
}
