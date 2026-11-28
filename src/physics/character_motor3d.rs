use super::{check_collision_3d, raycast_colliders_3d, Ray3D, Shape3D};
use crate::math::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharacterMoveState {
    Idle,
    Walk,
    Sprint,
    Crouch,
    Slide,
    Jump,
    DoubleJump,
    Fall,
    WallSlide,
    Mantle,
    LandingRecovery,
    Roll,
    Dash,
    Stagger,
    Swim,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FallTier {
    None,
    Soft,
    Medium,
    Hard,
    Extreme,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LandingEvent {
    pub tier: FallTier,
    pub impact_speed: f32,
    pub fall_distance: f32,
    pub damage: f32,
    pub roll_saved: bool,
    pub noise_radius: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MotorInput {
    pub wish_dir: Vec3,
    pub sprint: bool,
    pub crouch: bool,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub dash_pressed: bool,
    pub roll_pressed: bool,
    pub facing_yaw: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MotorConfig {
    pub radius: f32,
    pub standing_height: f32,
    pub crouch_height: f32,
    pub step_height: f32,
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub crouch_speed: f32,
    pub slide_speed: f32,
    pub dash_speed: f32,
    pub ground_accel: f32,
    pub ground_friction: f32,
    pub air_accel: f32,
    pub air_drag: f32,
    pub gravity: f32,
    pub apex_gravity_mult: f32,
    pub terminal_velocity: f32,
    pub jump_speed: f32,
    pub double_jump_speed: f32,
    pub wall_jump_up: f32,
    pub wall_jump_push: f32,
    pub wall_slide_max_fall: f32,
    pub coyote_time: f32,
    pub jump_buffer_time: f32,
    pub roll_buffer_time: f32,
    pub safe_fall_speed: f32,
    pub fall_damage_scale: f32,
    pub can_double_jump: bool,
    pub can_wall_jump: bool,
    pub can_mantle: bool,
}

impl Default for MotorConfig {
    fn default() -> Self {
        Self {
            radius: 0.40,
            standing_height: 1.75,
            crouch_height: 1.10,
            step_height: 0.55,
            walk_speed: 6.2,
            sprint_speed: 10.2,
            crouch_speed: 3.4,
            slide_speed: 13.0,
            dash_speed: 17.5,
            ground_accel: 26.0,
            ground_friction: 14.0,
            air_accel: 11.0,
            air_drag: 0.6,
            gravity: 24.0,
            apex_gravity_mult: 0.72,
            terminal_velocity: 32.0,
            jump_speed: 9.6,
            double_jump_speed: 8.8,
            wall_jump_up: 9.4,
            wall_jump_push: 8.8,
            wall_slide_max_fall: 3.4,
            coyote_time: 0.13,
            jump_buffer_time: 0.14,
            roll_buffer_time: 0.28,
            safe_fall_speed: 13.5,
            fall_damage_scale: 3.6,
            can_double_jump: true,
            can_wall_jump: true,
            can_mantle: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CharacterMotor3D {
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub state: CharacterMoveState,
    pub config: MotorConfig,

    pub is_on_floor: bool,
    pub is_on_wall: bool,
    pub is_on_ceiling: bool,
    pub wall_normal: Vec3,
    pub floor_normal: Vec3,

    pub is_crouching: bool,
    pub current_height: f32,
    pub jumps_left: u8,
    pub coyote_timer: f32,
    pub jump_buffer_timer: f32,
    pub roll_buffer_timer: f32,

    pub dash_timer: f32,
    pub slide_timer: f32,
    pub roll_timer: f32,
    pub recovery_timer: f32,
    pub stagger_timer: f32,
    pub mantle_timer: f32,
    mantle_duration: f32,
    mantle_start: Vec3,
    mantle_target: Vec3,

    pub air_time: f32,
    pub peak_y: f32,
    pub pre_impact_vy: f32,
    pub last_safe_pos: Vec3,
    used_double_jump: bool,
}

impl CharacterMotor3D {
    pub fn new(start_pos: Vec3, config: MotorConfig) -> Self {
        Self {
            position: start_pos,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            state: CharacterMoveState::Idle,
            current_height: config.standing_height,
            config,
            is_on_floor: false,
            is_on_wall: false,
            is_on_ceiling: false,
            wall_normal: Vec3::ZERO,
            floor_normal: Vec3::UP,
            is_crouching: false,
            jumps_left: 2,
            coyote_timer: 0.0,
            jump_buffer_timer: 0.0,
            roll_buffer_timer: 0.0,
            dash_timer: 0.0,
            slide_timer: 0.0,
            roll_timer: 0.0,
            recovery_timer: 0.0,
            stagger_timer: 0.0,
            mantle_timer: 0.0,
            mantle_duration: 0.26,
            mantle_start: start_pos,
            mantle_target: start_pos,
            air_time: 0.0,
            peak_y: start_pos.y,
            pre_impact_vy: 0.0,
            last_safe_pos: start_pos,
            used_double_jump: false,
        }
    }

    #[inline]
    pub fn current_shape(&self) -> Shape3D {
        Shape3D::Capsule {
            radius: self.config.radius,
            height: self.current_height,
        }
    }

    #[inline]
    pub fn feet_y(&self) -> f32 {
        self.position.y - self.current_height * 0.5
    }

    pub fn apply_knockback(&mut self, impulse: Vec3, stagger_secs: f32) {
        self.velocity += impulse;
        self.stagger_timer = self.stagger_timer.max(stagger_secs);
        self.mantle_timer = 0.0;
        self.slide_timer = 0.0;
        self.dash_timer = 0.0;
    }

    pub fn reset(&mut self, pos: Vec3) {
        self.position = pos;
        self.velocity = Vec3::ZERO;
        self.is_on_floor = false;
        self.is_on_wall = false;
        self.is_on_ceiling = false;
        self.is_crouching = false;
        self.current_height = self.config.standing_height;
        self.jumps_left = 2;
        self.coyote_timer = 0.0;
        self.jump_buffer_timer = 0.0;
        self.roll_buffer_timer = 0.0;
        self.dash_timer = 0.0;
        self.slide_timer = 0.0;
        self.roll_timer = 0.0;
        self.recovery_timer = 0.0;
        self.stagger_timer = 0.0;
        self.mantle_timer = 0.0;
        self.air_time = 0.0;
        self.peak_y = pos.y;
        self.pre_impact_vy = 0.0;
        self.last_safe_pos = pos;
        self.used_double_jump = false;
        self.state = CharacterMoveState::Idle;
    }

    /// Advances character physics by `dt` seconds against `obstacles`.
    /// Returns `Some(LandingEvent)` whenever transitioning from airborne to grounded.
    pub fn step(
        &mut self,
        input: &MotorInput,
        dt: f32,
        obstacles: &[(Vec3, Shape3D)],
    ) -> Option<LandingEvent> {
        if dt <= 0.0 {
            return None;
        }
        let dt = dt.min(0.05);

        // Update timers
        self.coyote_timer = (self.coyote_timer - dt).max(0.0);
        self.jump_buffer_timer = (self.jump_buffer_timer - dt).max(0.0);
        self.roll_buffer_timer = (self.roll_buffer_timer - dt).max(0.0);
        self.dash_timer = (self.dash_timer - dt).max(0.0);
        self.slide_timer = (self.slide_timer - dt).max(0.0);
        self.roll_timer = (self.roll_timer - dt).max(0.0);
        self.recovery_timer = (self.recovery_timer - dt).max(0.0);
        self.stagger_timer = (self.stagger_timer - dt).max(0.0);

        if input.jump_pressed {
            self.jump_buffer_timer = self.config.jump_buffer_time;
        }
        if input.roll_pressed && !self.is_on_floor {
            self.roll_buffer_timer = self.config.roll_buffer_time;
        }

        // Handle active ledge mantle interpolation
        if self.mantle_timer > 0.0 {
            self.mantle_timer = (self.mantle_timer - dt).max(0.0);
            let t = 1.0 - (self.mantle_timer / self.mantle_duration).clamp(0.0, 1.0);
            // Smoothstep arc: lift Y first, then advance XZ
            let y_t = (t * 1.45).clamp(0.0, 1.0);
            let xz_t = ((t - 0.18) / 0.82).clamp(0.0, 1.0);
            let sy = y_t * y_t * (3.0 - 2.0 * y_t);
            let sxz = xz_t * xz_t * (3.0 - 2.0 * xz_t);
            self.position = Vec3::new(
                self.mantle_start.x + (self.mantle_target.x - self.mantle_start.x) * sxz,
                self.mantle_start.y + (self.mantle_target.y - self.mantle_start.y) * sy,
                self.mantle_start.z + (self.mantle_target.z - self.mantle_start.z) * sxz,
            );
            self.velocity = Vec3::ZERO;
            self.state = CharacterMoveState::Mantle;
            if self.mantle_timer <= 0.0 {
                self.is_on_floor = true;
                self.jumps_left = if self.config.can_double_jump { 2 } else { 1 };
                self.coyote_timer = self.config.coyote_time;
                self.peak_y = self.position.y;
                self.air_time = 0.0;
                self.pre_impact_vy = 0.0;
            }
            return None;
        }

        let was_on_floor = self.is_on_floor;
        let wish_xz = Vec3::new(input.wish_dir.x, 0.0, input.wish_dir.z);
        let has_wish = wish_xz.length_squared() > 1e-4;
        let wish_norm = if has_wish {
            wish_xz.normalized()
        } else {
            Vec3::ZERO
        };

        // Update facing yaw smoothly when moving or explicitly provided
        if self.stagger_timer <= 0.0 && self.slide_timer <= 0.0 && self.roll_timer <= 0.0 {
            if has_wish {
                let target_yaw = (-wish_norm.x).atan2(-wish_norm.z);
                self.yaw = lerp_angle(self.yaw, target_yaw, (14.0 * dt).min(1.0));
            } else {
                self.yaw = lerp_angle(self.yaw, input.facing_yaw, (10.0 * dt).min(1.0));
            }
        }

        // Crouch & headroom ceiling validation
        let mut want_crouch = input.crouch;
        if !want_crouch && self.is_crouching {
            let delta_h = self.config.standing_height - self.current_height;
            let test_pos = self.position + Vec3::new(0.0, delta_h * 0.5 + 0.02, 0.0);
            let test_shape = Shape3D::Capsule {
                radius: self.config.radius * 0.92,
                height: self.config.standing_height,
            };
            if collides_any(test_pos, &test_shape, obstacles) {
                want_crouch = true; // Forced crouch under low ceiling
            }
        }

        if want_crouch && !self.is_crouching {
            let horiz_speed = self.velocity.xz_length();
            if self.is_on_floor && horiz_speed >= self.config.walk_speed * 1.12 && self.slide_timer <= 0.0 {
                self.slide_timer = 0.58;
                let slide_dir = if has_wish {
                    wish_norm
                } else {
                    Vec3::new(self.velocity.x, 0.0, self.velocity.z).normalized()
                };
                if slide_dir.length_squared() > 1e-4 {
                    self.velocity.x = slide_dir.x * self.config.slide_speed;
                    self.velocity.z = slide_dir.z * self.config.slide_speed;
                    self.yaw = (-slide_dir.x).atan2(-slide_dir.z);
                }
            }
            let diff = self.current_height - self.config.crouch_height;
            self.position.y -= diff * 0.5;
            self.current_height = self.config.crouch_height;
            self.is_crouching = true;
        } else if !want_crouch && self.is_crouching && self.slide_timer <= 0.0 {
            let diff = self.config.standing_height - self.current_height;
            self.position.y += diff * 0.5;
            self.current_height = self.config.standing_height;
            self.is_crouching = false;
        }

        // Dash trigger
        if input.dash_pressed && self.dash_timer <= 0.0 && self.stagger_timer <= 0.0 {
            self.dash_timer = 0.19;
            self.slide_timer = 0.0;
            let dash_dir = if has_wish {
                wish_norm
            } else {
                Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()).normalized()
            };
            self.velocity.x = dash_dir.x * self.config.dash_speed;
            self.velocity.z = dash_dir.z * self.config.dash_speed;
            self.velocity.y = self.velocity.y.max(0.0);
        }

        // Horizontal movement acceleration / friction
        if self.stagger_timer <= 0.0 && self.dash_timer <= 0.0 && self.roll_timer <= 0.0 {
            if self.slide_timer > 0.0 {
                // Slide friction
                let decay = (1.0 - 2.3 * dt).max(0.0);
                self.velocity.x *= decay;
                self.velocity.z *= decay;
            } else if self.is_on_floor {
                let speed_cap = if self.recovery_timer > 0.0 {
                    self.config.crouch_speed * 0.45
                } else if self.is_crouching {
                    self.config.crouch_speed
                } else if input.sprint && has_wish {
                    self.config.sprint_speed
                } else {
                    self.config.walk_speed
                };

                if has_wish {
                    let target_vx = wish_norm.x * speed_cap;
                    let target_vz = wish_norm.z * speed_cap;
                    let blend = (self.config.ground_accel * dt).min(1.0);
                    self.velocity.x += (target_vx - self.velocity.x) * blend;
                    self.velocity.z += (target_vz - self.velocity.z) * blend;
                } else {
                    let drop = (self.config.ground_friction * dt).min(1.0);
                    self.velocity.x *= 1.0 - drop;
                    self.velocity.z *= 1.0 - drop;
                }
            } else {
                // Airborne steering
                if has_wish {
                    let max_air = if input.sprint {
                        self.config.sprint_speed * 0.92
                    } else {
                        self.config.walk_speed * 1.02
                    };
                    let cur_h = Vec3::new(self.velocity.x, 0.0, self.velocity.z);
                    let target = wish_norm * max_air;
                    let delta_v = target - cur_h;
                    let accel_step = self.config.air_accel * dt;
                    let add = if delta_v.length() > accel_step {
                        delta_v.normalized() * accel_step
                    } else {
                        delta_v
                    };
                    self.velocity.x += add.x;
                    self.velocity.z += add.z;
                } else {
                    let drag = (1.0 - self.config.air_drag * dt).max(0.0);
                    self.velocity.x *= drag;
                    self.velocity.z *= drag;
                }
            }
        }

        // Jump, Wall Jump, and Double Jump (coyote + jump buffer)
        if self.jump_buffer_timer > 0.0 && self.stagger_timer <= 0.0 {
            if self.coyote_timer > 0.0 || self.is_on_floor {
                self.velocity.y = self.config.jump_speed;
                self.is_on_floor = false;
                self.coyote_timer = 0.0;
                self.jump_buffer_timer = 0.0;
                self.slide_timer = 0.0;
                self.recovery_timer = 0.0;
                self.used_double_jump = false;
                self.jumps_left = if self.config.can_double_jump { 1 } else { 0 };
            } else if self.config.can_wall_jump && self.is_on_wall && self.wall_normal.xz_length() > 0.3 {
                let wn = Vec3::new(self.wall_normal.x, 0.0, self.wall_normal.z).normalized();
                self.velocity.x = wn.x * self.config.wall_jump_push;
                self.velocity.z = wn.z * self.config.wall_jump_push;
                self.velocity.y = self.config.wall_jump_up;
                self.yaw = (-wn.x).atan2(-wn.z);
                self.jump_buffer_timer = 0.0;
                self.jumps_left = if self.config.can_double_jump { 1 } else { 0 };
                self.used_double_jump = false;
            } else if self.config.can_double_jump && self.jumps_left > 0 {
                self.velocity.y = self.config.double_jump_speed;
                if has_wish {
                    self.velocity.x = wish_norm.x * self.config.walk_speed * 1.15;
                    self.velocity.z = wish_norm.z * self.config.walk_speed * 1.15;
                }
                self.jumps_left -= 1;
                self.jump_buffer_timer = 0.0;
                self.used_double_jump = true;
            }
        }

        // Variable jump cut when releasing Jump early
        if !input.jump_held && self.velocity.y > 4.0 && self.dash_timer <= 0.0 {
            self.velocity.y *= (1.0 - 9.0 * dt).max(0.5);
        }

        // Gravity with apex hang factor & wall-slide damping
        let is_wall_sliding = !self.is_on_floor
            && self.is_on_wall
            && self.config.can_wall_jump
            && self.velocity.y < 0.0
            && has_wish
            && wish_norm.dot(self.wall_normal) < -0.25;

        let grav_mult = if self.velocity.y.abs() < 2.2 && !self.is_on_floor {
            self.config.apex_gravity_mult
        } else {
            1.0
        };
        if self.dash_timer <= 0.0 {
            self.velocity.y -= self.config.gravity * grav_mult * dt;
        } else {
            self.velocity.y = self.velocity.y.max(-1.0);
        }

        if is_wall_sliding {
            self.velocity.y = self.velocity.y.max(-self.config.wall_slide_max_fall);
        }
        self.velocity.y = self.velocity.y.max(-self.config.terminal_velocity);

        let pre_step_vy = self.velocity.y;
        self.resolve_move_and_slide(dt, obstacles);

        // Track falling metrics & detect landing impact
        if !self.is_on_floor {
            self.air_time += dt;
            self.peak_y = self.peak_y.max(self.position.y);
            if pre_step_vy < 0.0 {
                self.pre_impact_vy = self.pre_impact_vy.min(pre_step_vy);
            }
        }

        let mut landing_event = None;
        if !was_on_floor && self.is_on_floor {
            let impact_speed = (-pre_step_vy.min(self.pre_impact_vy)).max(0.0);
            let fall_distance = (self.peak_y - self.position.y).max(0.0);
            let tier = if impact_speed < 7.5 {
                FallTier::None
            } else if impact_speed < self.config.safe_fall_speed {
                FallTier::Soft
            } else if impact_speed < self.config.safe_fall_speed + 5.0 {
                FallTier::Medium
            } else if impact_speed < self.config.safe_fall_speed + 11.0 {
                FallTier::Hard
            } else {
                FallTier::Extreme
            };

            let raw_damage = if impact_speed > self.config.safe_fall_speed {
                let excess = impact_speed - self.config.safe_fall_speed;
                let mult = match tier {
                    FallTier::Medium => 0.72,
                    FallTier::Hard => 1.0,
                    FallTier::Extreme => 1.45,
                    _ => 0.0,
                };
                excess * self.config.fall_damage_scale * mult
            } else {
                0.0
            };

            let roll_saved = self.roll_buffer_timer > 0.0 && tier >= FallTier::Medium;
            let final_damage = if roll_saved {
                match tier {
                    FallTier::Medium => 0.0,
                    FallTier::Hard => raw_damage * 0.20,
                    FallTier::Extreme => raw_damage * 0.50,
                    _ => raw_damage,
                }
            } else {
                raw_damage
            };

            if roll_saved {
                self.roll_timer = 0.38;
                self.roll_buffer_timer = 0.0;
                let roll_dir = if has_wish {
                    wish_norm
                } else {
                    Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()).normalized()
                };
                self.velocity.x = roll_dir.x * self.config.sprint_speed * 1.06;
                self.velocity.z = roll_dir.z * self.config.sprint_speed * 1.06;
            } else if tier >= FallTier::Hard {
                self.recovery_timer = 0.34;
                self.velocity.x *= 0.25;
                self.velocity.z *= 0.25;
            }

            let noise_radius = match tier {
                FallTier::None => 0.0,
                FallTier::Soft => 3.5,
                FallTier::Medium => 7.5,
                FallTier::Hard => 12.0,
                FallTier::Extreme => 16.5,
            };

            if tier != FallTier::None {
                landing_event = Some(LandingEvent {
                    tier,
                    impact_speed,
                    fall_distance,
                    damage: final_damage,
                    roll_saved,
                    noise_radius,
                });
            }

            self.jumps_left = if self.config.can_double_jump { 2 } else { 1 };
            self.coyote_timer = self.config.coyote_time;
            self.air_time = 0.0;
            self.peak_y = self.position.y;
            self.pre_impact_vy = 0.0;
            self.used_double_jump = false;
        } else if self.is_on_floor {
            self.jumps_left = if self.config.can_double_jump { 2 } else { 1 };
            self.coyote_timer = self.config.coyote_time;
            self.peak_y = self.position.y;
            self.pre_impact_vy = 0.0;
            self.air_time = 0.0;
            self.used_double_jump = false;
            if self.floor_normal.y > 0.85 {
                self.last_safe_pos = self.position;
            }
        }

        // Ledge mantle detection while airborne & pressing into a climbable ledge
        if !self.is_on_floor
            && self.config.can_mantle
            && !self.is_crouching
            && self.stagger_timer <= 0.0
            && self.velocity.y > -6.5
            && self.velocity.y < 7.0
            && (has_wish || self.is_on_wall)
        {
            let probe_dir = if has_wish {
                wish_norm
            } else {
                Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()).normalized()
            };
            self.try_start_mantle(probe_dir, obstacles);
        }

        // Resolve canonical movement state
        self.state = if self.mantle_timer > 0.0 {
            CharacterMoveState::Mantle
        } else if self.stagger_timer > 0.0 {
            CharacterMoveState::Stagger
        } else if self.roll_timer > 0.0 {
            CharacterMoveState::Roll
        } else if self.dash_timer > 0.0 {
            CharacterMoveState::Dash
        } else if self.recovery_timer > 0.0 {
            CharacterMoveState::LandingRecovery
        } else if !self.is_on_floor {
            if is_wall_sliding {
                CharacterMoveState::WallSlide
            } else if self.used_double_jump && self.velocity.y > -2.5 {
                CharacterMoveState::DoubleJump
            } else if self.velocity.y > 0.5 {
                CharacterMoveState::Jump
            } else {
                CharacterMoveState::Fall
            }
        } else if self.slide_timer > 0.0 {
            CharacterMoveState::Slide
        } else if self.is_crouching {
            CharacterMoveState::Crouch
        } else {
            let h_spd = self.velocity.xz_length();
            if h_spd > self.config.walk_speed * 1.15 && input.sprint {
                CharacterMoveState::Sprint
            } else if h_spd > 0.35 {
                CharacterMoveState::Walk
            } else {
                CharacterMoveState::Idle
            }
        };

        landing_event
    }

    fn resolve_move_and_slide(&mut self, dt: f32, obstacles: &[(Vec3, Shape3D)]) {
        let was_grounded = self.is_on_floor;
        self.is_on_floor = false;
        self.is_on_wall = false;
        self.is_on_ceiling = false;
        self.wall_normal = Vec3::ZERO;
        self.floor_normal = Vec3::UP;

        let shape = self.current_shape();
        let steps = 4;
        let step_dt = dt / steps as f32;
        let mut cur_pos = self.position;

        for _ in 0..steps {
            let pre_pos = cur_pos;
            let pre_vel = self.velocity;
            cur_pos += self.velocity * step_dt;

            let mut hit_step_blocker = false;
            for (obs_pos, obs_shape) in obstacles {
                if let Some(col) = check_collision_3d(cur_pos, &shape, *obs_pos, obs_shape) {
                    cur_pos += col.normal * col.depth;

                    let vn = self.velocity.dot(col.normal);
                    if vn < 0.0 {
                        self.velocity -= col.normal * vn;
                    }

                    if col.normal.y > 0.6 {
                        self.is_on_floor = true;
                        self.floor_normal = col.normal;
                    } else if col.normal.y < -0.6 {
                        self.is_on_ceiling = true;
                    }
                    if col.normal.y < 0.6 && (col.normal.x.abs() > 0.25 || col.normal.z.abs() > 0.25) {
                        hit_step_blocker = true;
                    }
                    if col.normal.y.abs() < 0.45 && (col.normal.x.abs() > 0.3 || col.normal.z.abs() > 0.3) {
                        self.is_on_wall = true;
                        self.wall_normal = col.normal;
                    }
                }
            }

            // Real stair / curb step-up when grounded and blocked horizontally
            if hit_step_blocker
                && (was_grounded || self.is_on_floor)
                && self.config.step_height > 0.05
                && pre_vel.xz_length() > 0.2
            {
                if let Some(stepped) = self.try_step_up(pre_pos, cur_pos, pre_vel, step_dt, obstacles) {
                    cur_pos = stepped;
                    self.velocity.x = pre_vel.x;
                    self.velocity.y = pre_vel.y.min(0.0);
                    self.velocity.z = pre_vel.z;
                    self.is_on_floor = true;
                    self.is_on_wall = false;
                }
            }
        }

        self.position = cur_pos;
    }

    fn try_step_up(
        &self,
        pre_pos: Vec3,
        blocked_pos: Vec3,
        pre_vel: Vec3,
        step_dt: f32,
        obstacles: &[(Vec3, Shape3D)],
    ) -> Option<Vec3> {
        let shape = self.current_shape();
        let mut up_pos = pre_pos + Vec3::new(0.0, self.config.step_height, 0.0);
        // Ensure upward lift doesn't crush into a ceiling
        for (obs_pos, obs_shape) in obstacles {
            if let Some(col) = check_collision_3d(up_pos, &shape, *obs_pos, obs_shape) {
                if col.normal.y < -0.3 {
                    return None;
                }
                up_pos += col.normal * col.depth;
            }
        }

        // Advance horizontally at raised height along intended pre-collision velocity
        let mut fwd_pos = Vec3::new(
            up_pos.x + pre_vel.x * step_dt,
            up_pos.y,
            up_pos.z + pre_vel.z * step_dt,
        );
        for (obs_pos, obs_shape) in obstacles {
            if let Some(col) = check_collision_3d(fwd_pos, &shape, *obs_pos, obs_shape) {
                fwd_pos += col.normal * col.depth;
            }
        }

        let blocked_horiz = Vec3::new(blocked_pos.x - pre_pos.x, 0.0, blocked_pos.z - pre_pos.z).length_squared();
        let stepped_horiz = Vec3::new(fwd_pos.x - pre_pos.x, 0.0, fwd_pos.z - pre_pos.z).length_squared();
        if stepped_horiz <= blocked_horiz + 1e-6 {
            return None;
        }

        // Sweep down in fine increments from raised `fwd_pos.y` to `pre_pos.y` so
        // capsule rounded bottom finds the exact step edge or top surface smoothly.
        let sweep_steps = 8;
        let max_drop = self.config.step_height + 0.04;
        for si in 1..=sweep_steps {
            let frac = si as f32 / sweep_steps as f32;
            let mut probe = Vec3::new(fwd_pos.x, fwd_pos.y - max_drop * frac, fwd_pos.z);
            let mut landed = false;
            for (obs_pos, obs_shape) in obstacles {
                if let Some(col) = check_collision_3d(probe, &shape, *obs_pos, obs_shape) {
                    if col.normal.y > 0.18 {
                        landed = true;
                    }
                    probe += col.normal * col.depth;
                }
            }
            if landed {
                let dy = probe.y - pre_pos.y;
                if dy > 0.005 && dy <= self.config.step_height + 0.05 {
                    return Some(probe);
                }
            }
        }
        None
    }

    fn try_start_mantle(&mut self, forward_xz: Vec3, obstacles: &[(Vec3, Shape3D)]) {
        if forward_xz.length_squared() < 1e-4 {
            return;
        }
        let half_h = self.current_height * 0.5;
        let reach = self.config.radius + 0.62;

        // 1. Overhead ray must be clear (space above the ledge to stand)
        let head_origin = self.position + Vec3::new(0.0, half_h + 0.45, 0.0);
        let head_ray = Ray3D::new(head_origin, forward_xz);
        if raycast_colliders_3d(head_ray, reach + 0.35, obstacles).is_some() {
            return;
        }

        // 2. Downward ray ahead of the player to find top surface of ledge
        let down_origin = self.position + forward_xz * reach + Vec3::new(0.0, half_h + 0.45, 0.0);
        let down_ray = Ray3D::new(down_origin, Vec3::DOWN);
        let Some((_, hit_d, hit_n)) =
            raycast_colliders_3d(down_ray, self.current_height + 0.5, obstacles)
        else {
            return;
        };
        if hit_n.y < 0.75 {
            return;
        }

        let ledge_y = down_origin.y - hit_d;
        let climb_delta = ledge_y - self.feet_y();
        if !(0.45..=1.65).contains(&climb_delta) {
            return;
        }

        let target = Vec3::new(
            down_origin.x,
            ledge_y + self.config.standing_height * 0.5 + 0.04,
            down_origin.z,
        );
        let standing_shape = Shape3D::Capsule {
            radius: self.config.radius * 0.92,
            height: self.config.standing_height,
        };
        if collides_any(target, &standing_shape, obstacles) {
            return;
        }

        self.mantle_start = self.position;
        self.mantle_target = target;
        self.mantle_duration = 0.26;
        self.mantle_timer = 0.26;
        self.is_crouching = false;
        self.current_height = self.config.standing_height;
        self.velocity = Vec3::ZERO;
        self.state = CharacterMoveState::Mantle;
    }
}

#[inline]
fn collides_any(pos: Vec3, shape: &Shape3D, obstacles: &[(Vec3, Shape3D)]) -> bool {
    obstacles
        .iter()
        .any(|(op, os)| check_collision_3d(pos, shape, *op, os).is_some())
}

#[inline]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a) % std::f32::consts::TAU;
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    } else if diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t.clamp(0.0, 1.0)
}
