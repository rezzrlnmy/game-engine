use crate::math::{Mat4, Vec3};
use crate::render::{Canvas, Color};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Standardized 15-bone humanoid indices.
pub mod humanoid_bones {
    pub const HIPS: usize = 0;
    pub const SPINE: usize = 1;
    pub const CHEST: usize = 2;
    pub const NECK: usize = 3;
    pub const HEAD: usize = 4;
    pub const SHOULDER_L: usize = 5;
    pub const UPPER_ARM_L: usize = 6;
    pub const FOREARM_L: usize = 7;
    pub const SHOULDER_R: usize = 8;
    pub const UPPER_ARM_R: usize = 9;
    pub const FOREARM_R: usize = 10;
    pub const THIGH_L: usize = 11;
    pub const SHIN_L: usize = 12;
    pub const THIGH_R: usize = 13;
    pub const SHIN_R: usize = 14;

    pub const UPPER_BODY_INDICES: &[usize] = &[
        SPINE,
        CHEST,
        NECK,
        HEAD,
        SHOULDER_L,
        UPPER_ARM_L,
        FOREARM_L,
        SHOULDER_R,
        UPPER_ARM_R,
        FOREARM_R,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoneTransform {
    pub position: Vec3,
    /// Local Euler rotation in radians (YXZ order matching `Mat4::from_euler_yxz`).
    pub rotation: Vec3,
    pub scale: Vec3,
}

impl Default for BoneTransform {
    fn default() -> Self {
        Self::identity()
    }
}

impl BoneTransform {
    #[inline]
    pub const fn identity() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }

    #[inline]
    pub const fn from_pos(position: Vec3) -> Self {
        Self {
            position,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }

    #[inline]
    pub const fn from_pos_rot(position: Vec3, rotation: Vec3) -> Self {
        Self {
            position,
            rotation,
            scale: Vec3::ONE,
        }
    }

    #[inline]
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let w = t.clamp(0.0, 1.0);
        Self {
            position: self.position.lerp(other.position, w),
            rotation: self.rotation.lerp(other.rotation, w),
            scale: self.scale.lerp(other.scale, w),
        }
    }

    #[inline]
    pub fn to_mat4(&self) -> Mat4 {
        Mat4::from_trs(self.position, self.rotation, self.scale)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub rest_pose: BoneTransform,
    pub length: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BonePose {
    pub locals: Vec<BoneTransform>,
}

impl BonePose {
    pub fn blend(&self, other: &BonePose, weight: f32) -> BonePose {
        let w = weight.clamp(0.0, 1.0);
        let len = self.locals.len().min(other.locals.len());
        let mut locals = Vec::with_capacity(self.locals.len());
        for i in 0..len {
            locals.push(self.locals[i].lerp(&other.locals[i], w));
        }
        for i in len..self.locals.len() {
            locals.push(self.locals[i]);
        }
        BonePose { locals }
    }

    pub fn blend_subset(&mut self, other: &BonePose, indices: &[usize], weight: f32) {
        let w = weight.clamp(0.0, 1.0);
        for &idx in indices {
            if idx < self.locals.len() && idx < other.locals.len() {
                self.locals[idx] = self.locals[idx].lerp(&other.locals[idx], w);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub bind_pose: BonePose,
    pub current_pose: BonePose,
    pub world_matrices: Vec<Mat4>,
}

impl Default for Skeleton {
    fn default() -> Self {
        Self::new()
    }
}

impl Skeleton {
    pub fn new() -> Self {
        Self {
            bones: Vec::new(),
            bind_pose: BonePose::default(),
            current_pose: BonePose::default(),
            world_matrices: Vec::new(),
        }
    }

    pub fn add_bone(
        &mut self,
        name: &str,
        parent: Option<usize>,
        rest_pose: BoneTransform,
        length: f32,
    ) -> usize {
        let idx = self.bones.len();
        self.bones.push(Bone {
            name: name.to_string(),
            parent,
            rest_pose,
            length: length.max(0.0),
        });
        self.bind_pose.locals.push(rest_pose);
        self.current_pose.locals.push(rest_pose);
        self.world_matrices.push(Mat4::IDENTITY);
        idx
    }

    pub fn find_bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    pub fn reset_to_bind_pose(&mut self) {
        self.current_pose = self.bind_pose.clone();
    }

    /// Evaluates forward kinematics for all bones from `root_matrix`.
    pub fn compute_world_matrices(&mut self, root_matrix: Mat4) {
        if self.world_matrices.len() != self.bones.len() {
            self.world_matrices.resize(self.bones.len(), Mat4::IDENTITY);
        }
        for i in 0..self.bones.len() {
            let local_m = self
                .current_pose
                .locals
                .get(i)
                .copied()
                .unwrap_or(self.bones[i].rest_pose)
                .to_mat4();
            let parent_m = match self.bones[i].parent {
                Some(pi) if pi < i => self.world_matrices[pi],
                _ => root_matrix,
            };
            self.world_matrices[i] = parent_m * local_m;
        }
    }

    #[inline]
    pub fn bone_world_position(&self, idx: usize) -> Vec3 {
        self.world_matrices
            .get(idx)
            .map(|m| m.translation())
            .unwrap_or(Vec3::ZERO)
    }

    /// Analytical Law-of-Cosines two-bone IK solver for downward-pointing limbs (arms/legs).
    /// Blends the computed joint angles by `weight` (`0.0..=1.0`) and refreshes world matrices.
    pub fn solve_two_bone_ik(
        &mut self,
        upper_idx: usize,
        lower_idx: usize,
        root_matrix: Mat4,
        target_world: Vec3,
        pole_world: Vec3,
        weight: f32,
    ) {
        let w = weight.clamp(0.0, 1.0);
        if w <= 1e-4 || upper_idx >= self.bones.len() || lower_idx >= self.bones.len() {
            return;
        }
        self.compute_world_matrices(root_matrix);

        let parent_world = match self.bones[upper_idx].parent {
            Some(pi) if pi < self.world_matrices.len() => self.world_matrices[pi],
            _ => root_matrix,
        };
        let inv_parent = parent_world.inverse().unwrap_or(Mat4::IDENTITY);
        let upper_pos = self.current_pose.locals[upper_idx].position;
        let target_local = inv_parent.transform_point(target_world);
        let pole_local = inv_parent.transform_point(pole_world);

        let l1 = self.bones[upper_idx].length.max(0.05);
        let l2 = self.bones[lower_idx].length.max(0.05);
        let to_target = target_local - upper_pos;
        let raw_dist = to_target.length();
        let dir = if raw_dist > 1e-5 {
            to_target / raw_dist
        } else {
            Vec3::DOWN
        };
        let d = raw_dist.clamp((l1 - l2).abs() + 0.01, (l1 + l2) * 0.996);

        let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
        let angle_a = cos_a.acos();

        let mut ortho_pole = pole_local - upper_pos;
        ortho_pole -= dir * ortho_pole.dot(dir);
        if ortho_pole.length_squared() < 1e-6 {
            let fallback = if dir.z.abs() < 0.9 {
                Vec3::FORWARD
            } else {
                Vec3::RIGHT
            };
            ortho_pole = fallback - dir * fallback.dot(dir);
        }
        let pole_dir = ortho_pole.normalized();

        let t1 = (dir * angle_a.cos() + pole_dir * angle_a.sin()).normalized();
        let lower_joint = upper_pos + t1 * l1;
        let target_clamped = upper_pos + dir * d;
        let t2 = (target_clamped - lower_joint).normalized();

        let cross_12 = t1.cross(t2);
        let right = if cross_12.length_squared() > 1e-6 {
            cross_12.normalized()
        } else {
            pole_dir.cross(t1).normalized()
        };
        let up = -t1;
        let back = right.cross(up).normalized();
        let upper_rot_target = euler_yxz_from_basis(right, up, back);

        let hinge_angle = t1.dot(t2).clamp(-1.0, 1.0).acos();
        let lower_rot_target = Vec3::new(hinge_angle, 0.0, 0.0);

        if upper_rot_target.x.is_finite()
            && upper_rot_target.y.is_finite()
            && upper_rot_target.z.is_finite()
            && lower_rot_target.x.is_finite()
        {
            self.current_pose.locals[upper_idx].rotation = self.current_pose.locals[upper_idx]
                .rotation
                .lerp(upper_rot_target, w);
            self.current_pose.locals[lower_idx].rotation = self.current_pose.locals[lower_idx]
                .rotation
                .lerp(lower_rot_target, w);
            self.compute_world_matrices(root_matrix);
        }
    }

    /// Aims `bone_idx` (e.g., HEAD) smoothly toward a world-space point within yaw/pitch clamps.
    pub fn apply_look_at(
        &mut self,
        bone_idx: usize,
        root_matrix: Mat4,
        target_world: Vec3,
        max_yaw: f32,
        max_pitch: f32,
        weight: f32,
    ) {
        let w = weight.clamp(0.0, 1.0);
        if w <= 1e-4 || bone_idx >= self.bones.len() {
            return;
        }
        self.compute_world_matrices(root_matrix);
        let parent_world = match self.bones[bone_idx].parent {
            Some(pi) if pi < self.world_matrices.len() => self.world_matrices[pi],
            _ => root_matrix,
        };
        let Some(inv_parent) = parent_world.inverse() else {
            return;
        };
        let target_in_parent = inv_parent.transform_point(target_world);
        let bone_pos = self.current_pose.locals[bone_idx].position;
        let to_tgt = target_in_parent - bone_pos;
        let dist = to_tgt.length();
        if dist < 1e-4 {
            return;
        }
        let dir = to_tgt / dist;
        // Forward is -Z
        let yaw = (-dir.x).atan2(-dir.z).clamp(-max_yaw, max_yaw);
        let xz_len = (dir.x * dir.x + dir.z * dir.z).sqrt().max(1e-4);
        let pitch = (dir.y).atan2(xz_len).clamp(-max_pitch, max_pitch);

        let cur = self.current_pose.locals[bone_idx].rotation;
        self.current_pose.locals[bone_idx].rotation = cur.lerp(Vec3::new(pitch, yaw, 0.0), w);
        self.compute_world_matrices(root_matrix);
    }

    /// Builds a standardized 15-bone humanoid rig centered so standing feet touch `y = -0.875 * scale`.
    pub fn humanoid(scale: f32) -> Self {
        use humanoid_bones::*;
        let mut sk = Self::new();
        let s = scale.max(0.2);

        let hips = sk.add_bone("Hips", None, BoneTransform::identity(), 0.12 * s);
        debug_assert_eq!(hips, HIPS);

        let spine = sk.add_bone(
            "Spine",
            Some(hips),
            BoneTransform::from_pos(Vec3::new(0.0, 0.14 * s, 0.0)),
            0.22 * s,
        );
        debug_assert_eq!(spine, SPINE);

        let chest = sk.add_bone(
            "Chest",
            Some(spine),
            BoneTransform::from_pos(Vec3::new(0.0, 0.22 * s, 0.0)),
            0.26 * s,
        );
        debug_assert_eq!(chest, CHEST);

        let neck = sk.add_bone(
            "Neck",
            Some(chest),
            BoneTransform::from_pos(Vec3::new(0.0, 0.24 * s, 0.0)),
            0.10 * s,
        );
        debug_assert_eq!(neck, NECK);

        let head = sk.add_bone(
            "Head",
            Some(neck),
            BoneTransform::from_pos(Vec3::new(0.0, 0.14 * s, 0.0)),
            0.24 * s,
        );
        debug_assert_eq!(head, HEAD);

        // Left & Right Arms
        let sh_l = sk.add_bone(
            "ShoulderL",
            Some(chest),
            BoneTransform::from_pos(Vec3::new(-0.24 * s, 0.19 * s, 0.0)),
            0.12 * s,
        );
        debug_assert_eq!(sh_l, SHOULDER_L);
        let ua_l = sk.add_bone(
            "UpperArmL",
            Some(sh_l),
            BoneTransform::from_pos(Vec3::new(-0.12 * s, -0.02 * s, 0.0)),
            0.28 * s,
        );
        debug_assert_eq!(ua_l, UPPER_ARM_L);
        let fa_l = sk.add_bone(
            "ForearmL",
            Some(ua_l),
            BoneTransform::from_pos(Vec3::new(0.0, -0.28 * s, 0.0)),
            0.26 * s,
        );
        debug_assert_eq!(fa_l, FOREARM_L);

        let sh_r = sk.add_bone(
            "ShoulderR",
            Some(chest),
            BoneTransform::from_pos(Vec3::new(0.24 * s, 0.19 * s, 0.0)),
            0.12 * s,
        );
        debug_assert_eq!(sh_r, SHOULDER_R);
        let ua_r = sk.add_bone(
            "UpperArmR",
            Some(sh_r),
            BoneTransform::from_pos(Vec3::new(0.12 * s, -0.02 * s, 0.0)),
            0.28 * s,
        );
        debug_assert_eq!(ua_r, UPPER_ARM_R);
        let fa_r = sk.add_bone(
            "ForearmR",
            Some(ua_r),
            BoneTransform::from_pos(Vec3::new(0.0, -0.28 * s, 0.0)),
            0.26 * s,
        );
        debug_assert_eq!(fa_r, FOREARM_R);

        // Left & Right Legs (Thigh 0.43 + Shin 0.44 = 0.87 down from Hips)
        let th_l = sk.add_bone(
            "ThighL",
            Some(hips),
            BoneTransform::from_pos(Vec3::new(-0.15 * s, -0.04 * s, 0.0)),
            0.43 * s,
        );
        debug_assert_eq!(th_l, THIGH_L);
        let sh_leg_l = sk.add_bone(
            "ShinL",
            Some(th_l),
            BoneTransform::from_pos(Vec3::new(0.0, -0.43 * s, 0.0)),
            0.41 * s,
        );
        debug_assert_eq!(sh_leg_l, SHIN_L);

        let th_r = sk.add_bone(
            "ThighR",
            Some(hips),
            BoneTransform::from_pos(Vec3::new(0.15 * s, -0.04 * s, 0.0)),
            0.43 * s,
        );
        debug_assert_eq!(th_r, THIGH_R);
        let sh_leg_r = sk.add_bone(
            "ShinR",
            Some(th_r),
            BoneTransform::from_pos(Vec3::new(0.0, -0.43 * s, 0.0)),
            0.41 * s,
        );
        debug_assert_eq!(sh_leg_r, SHIN_R);

        sk
    }
}

/// Renders bone hierarchy segments and joint markers over the scene for live debug inspection.
pub fn draw_skeleton_debug(canvas: &mut Canvas, skeleton: &Skeleton, color: Color) {
    for (idx, bone) in skeleton.bones.iter().enumerate() {
        let pos = skeleton.bone_world_position(idx);
        if let Some(pi) = bone.parent {
            let parent_pos = skeleton.bone_world_position(pi);
            canvas.draw_bone_segment_3d(parent_pos, pos, color);
        } else {
            canvas.draw_bone_segment_3d(pos, pos + Vec3::UP * 0.12, color);
        }
        // End-effector tip line for terminal bones (Head, Forearms, Shins)
        if matches!(
            idx,
            humanoid_bones::HEAD
                | humanoid_bones::FOREARM_L
                | humanoid_bones::FOREARM_R
                | humanoid_bones::SHIN_L
                | humanoid_bones::SHIN_R
        ) {
            if let Some(m) = skeleton.world_matrices.get(idx) {
                let tip_dir = if idx == humanoid_bones::HEAD {
                    Vec3::UP * bone.length
                } else {
                    Vec3::DOWN * bone.length
                };
                let tip = m.transform_point(tip_dir);
                canvas.draw_bone_segment_3d(pos, tip, color);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimbMeshKind {
    Cube,
    Sphere,
    Capsule,
    Cylinder,
    Pyramid,
    Torus,
}

#[derive(Debug, Clone)]
pub struct BoneAttachment {
    pub bone_idx: usize,
    pub mesh_kind: LimbMeshKind,
    pub local_offset: Vec3,
    pub local_rot: Vec3,
    pub scale: Vec3,
    pub color: Color,
    pub emissive: Color,
    pub specular: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanoidAnimState {
    Idle,
    Walk,
    Sprint,
    CrouchIdle,
    CrouchWalk,
    Slide,
    JumpRise,
    DoubleJumpFlip,
    AirFall,
    WallSlide,
    Mantle,
    HardLanding,
    TacticalRoll,
    Dash,
    Stagger,
    Swim,
    RagdollCollapse,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UpperBodyAction {
    None,
    AimRifle { pitch: f32, recoil: f32 },
    MeleeWindup { progress: f32 },
    MeleeSlash { progress: f32 },
    GroundSlamWindup { progress: f32 },
    GroundSlamImpact { progress: f32 },
    PulseCast { progress: f32 },
}

#[derive(Debug, Clone, Copy)]
pub struct HumanoidAnimParams {
    pub state: HumanoidAnimState,
    pub speed_xz: f32,
    pub velocity_y: f32,
    pub turn_rate: f32,
    pub upper_action: UpperBodyAction,
    pub landing_squash: f32,
}

impl Default for HumanoidAnimParams {
    fn default() -> Self {
        Self {
            state: HumanoidAnimState::Idle,
            speed_xz: 0.0,
            velocity_y: 0.0,
            turn_rate: 0.0,
            upper_action: UpperBodyAction::None,
            landing_squash: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HumanoidAnimator {
    pub state: HumanoidAnimState,
    prev_pose: Option<BonePose>,
    pub cycle_time: f32,
    pub state_time: f32,
    blend_elapsed: f32,
    blend_duration: f32,
    pub squash_amount: f32,
    squash_vel: f32,
    bank_roll: f32,
}

impl Default for HumanoidAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl HumanoidAnimator {
    pub fn new() -> Self {
        Self {
            state: HumanoidAnimState::Idle,
            prev_pose: None,
            cycle_time: 0.0,
            state_time: 0.0,
            blend_elapsed: 1.0,
            blend_duration: 0.12,
            squash_amount: 0.0,
            squash_vel: 0.0,
            bank_roll: 0.0,
        }
    }

    pub fn trigger_squash(&mut self, impact: f32) {
        self.squash_amount = (self.squash_amount + impact).clamp(0.0, 0.35);
    }

    pub fn update(&mut self, skeleton: &mut Skeleton, params: &HumanoidAnimParams, dt: f32) {
        if params.landing_squash > 0.0 {
            self.trigger_squash(params.landing_squash);
        }

        if params.state != self.state {
            self.prev_pose = Some(skeleton.current_pose.clone());
            self.blend_elapsed = 0.0;
            self.blend_duration = match params.state {
                HumanoidAnimState::HardLanding
                | HumanoidAnimState::TacticalRoll
                | HumanoidAnimState::Dash
                | HumanoidAnimState::Slide => 0.07,
                HumanoidAnimState::RagdollCollapse | HumanoidAnimState::Dead => 0.18,
                _ => 0.12,
            };
            self.state = params.state;
            self.state_time = 0.0;
        }

        let dt = dt.clamp(0.0, 0.1);
        self.state_time += dt;
        self.blend_elapsed += dt;

        // Spring-damped squash recovery
        let spring_k = 180.0;
        let damp = 18.0;
        let acc = -spring_k * self.squash_amount - damp * self.squash_vel;
        self.squash_vel += acc * dt;
        self.squash_amount = (self.squash_amount + self.squash_vel * dt).clamp(-0.08, 0.38);

        let target_bank = (-params.turn_rate * 0.08).clamp(-0.22, 0.22);
        self.bank_roll += (target_bank - self.bank_roll) * (dt * 10.0).min(1.0);

        let cycle_speed = match params.state {
            HumanoidAnimState::Walk => (params.speed_xz * 1.35).clamp(4.0, 9.5),
            HumanoidAnimState::Sprint => (params.speed_xz * 1.28).clamp(8.5, 14.5),
            HumanoidAnimState::CrouchWalk => (params.speed_xz * 1.45).clamp(3.2, 7.0),
            HumanoidAnimState::Swim => 6.0,
            HumanoidAnimState::Idle | HumanoidAnimState::CrouchIdle => 2.2,
            _ => 4.0,
        };
        self.cycle_time = (self.cycle_time + dt * cycle_speed) % (TAU * 64.0);

        let mut target_pose = skeleton.bind_pose.clone();
        self.build_locomotion_pose(&mut target_pose, params);
        self.apply_upper_body_action(&mut target_pose, params.upper_action);

        // Apply spring squash onto hips position
        if !target_pose.locals.is_empty() && self.squash_amount.abs() > 1e-4 {
            target_pose.locals[humanoid_bones::HIPS].position.y -= self.squash_amount * 0.55;
            target_pose.locals[humanoid_bones::SPINE].rotation.x -= self.squash_amount * 0.7;
            target_pose.locals[humanoid_bones::THIGH_L].rotation.x += self.squash_amount * 1.1;
            target_pose.locals[humanoid_bones::THIGH_R].rotation.x += self.squash_amount * 1.1;
            target_pose.locals[humanoid_bones::SHIN_L].rotation.x -= self.squash_amount * 2.0;
            target_pose.locals[humanoid_bones::SHIN_R].rotation.x -= self.squash_amount * 2.0;
        }

        if let Some(ref prev) = self.prev_pose {
            let alpha = (self.blend_elapsed / self.blend_duration.max(0.01)).clamp(0.0, 1.0);
            let smooth = alpha * alpha * (3.0 - 2.0 * alpha);
            skeleton.current_pose = prev.blend(&target_pose, smooth);
            if alpha >= 1.0 {
                self.prev_pose = None;
            }
        } else {
            skeleton.current_pose = target_pose;
        }
    }

    fn build_locomotion_pose(&self, pose: &mut BonePose, params: &HumanoidAnimParams) {
        use humanoid_bones::*;
        let l = &mut pose.locals;
        if l.len() <= SHIN_R {
            return;
        }
        let ph = self.cycle_time;
        let st = self.state_time;

        match params.state {
            HumanoidAnimState::Idle => {
                let breathe = ph.sin();
                l[HIPS].position.y += breathe * 0.018;
                l[CHEST].rotation.x = breathe * 0.03;
                l[UPPER_ARM_L].rotation = Vec3::new(0.08, 0.0, -0.14 - breathe * 0.03);
                l[UPPER_ARM_R].rotation = Vec3::new(0.08, 0.0, 0.14 + breathe * 0.03);
                l[FOREARM_L].rotation.x = 0.25;
                l[FOREARM_R].rotation.x = 0.25;
                l[THIGH_L].rotation.x = 0.04;
                l[THIGH_R].rotation.x = -0.04;
            }
            HumanoidAnimState::Walk | HumanoidAnimState::Sprint => {
                let is_sprint = params.state == HumanoidAnimState::Sprint;
                let s = ph.sin();
                let c = ph.cos();
                let amp = if is_sprint { 0.86 } else { 0.56 };
                let lean = if is_sprint { -0.24 } else { -0.08 };

                l[HIPS].position.y += (ph * 2.0).cos().abs() * if is_sprint { 0.065 } else { 0.032 };
                l[HIPS].rotation.y = s * if is_sprint { 0.18 } else { 0.10 };
                l[HIPS].rotation.z = self.bank_roll;
                l[SPINE].rotation.x = lean;
                l[CHEST].rotation.y = -s * if is_sprint { 0.22 } else { 0.12 };
                l[CHEST].rotation.x = lean * 0.5;
                l[HEAD].rotation.x = -lean * 0.8;

                // Legs: +rx swings forward (-Z), knee negative bends backward
                l[THIGH_L].rotation.x = s * amp;
                l[THIGH_R].rotation.x = -s * amp;
                l[SHIN_L].rotation.x = (-c * 0.65 - 0.38).min(-0.08) * if is_sprint { 1.35 } else { 1.0 };
                l[SHIN_R].rotation.x = (c * 0.65 - 0.38).min(-0.08) * if is_sprint { 1.35 } else { 1.0 };

                // Opposite arm swing
                l[UPPER_ARM_L].rotation = Vec3::new(-s * amp * 0.85, 0.0, -0.15);
                l[UPPER_ARM_R].rotation = Vec3::new(s * amp * 0.85, 0.0, 0.15);
                l[FOREARM_L].rotation.x = if is_sprint { 1.15 } else { 0.52 };
                l[FOREARM_R].rotation.x = if is_sprint { 1.15 } else { 0.52 };
            }
            HumanoidAnimState::CrouchIdle | HumanoidAnimState::CrouchWalk => {
                let moving = params.state == HumanoidAnimState::CrouchWalk;
                let s = if moving { ph.sin() } else { 0.0 };
                l[HIPS].position.y -= 0.34;
                l[SPINE].rotation.x = -0.36;
                l[CHEST].rotation.x = -0.22;
                l[HEAD].rotation.x = 0.42;

                l[THIGH_L].rotation.x = 0.72 + s * 0.42;
                l[SHIN_L].rotation.x = -1.25 - (if moving { ph.cos() * 0.25 } else { 0.0 });
                l[THIGH_R].rotation.x = 0.58 - s * 0.42;
                l[SHIN_R].rotation.x = -1.18 + (if moving { ph.cos() * 0.25 } else { 0.0 });

                l[UPPER_ARM_L].rotation = Vec3::new(0.25 - s * 0.3, 0.0, -0.25);
                l[UPPER_ARM_R].rotation = Vec3::new(0.25 + s * 0.3, 0.0, 0.25);
                l[FOREARM_L].rotation.x = 0.75;
                l[FOREARM_R].rotation.x = 0.75;
            }
            HumanoidAnimState::Slide => {
                l[HIPS].position.y -= 0.44;
                l[HIPS].rotation.x = 0.58;
                l[HIPS].rotation.y = 0.25;
                l[SPINE].rotation.x = 0.25;
                l[HEAD].rotation.x = -0.45;
                l[THIGH_L].rotation.x = 1.18;
                l[SHIN_L].rotation.x = -0.12;
                l[THIGH_R].rotation.x = 0.28;
                l[SHIN_R].rotation.x = -1.35;
                l[UPPER_ARM_L].rotation = Vec3::new(-0.45, 0.0, -0.52);
                l[UPPER_ARM_R].rotation = Vec3::new(0.38, 0.0, 0.45);
                l[FOREARM_L].rotation.x = 0.5;
                l[FOREARM_R].rotation.x = 0.6;
            }
            HumanoidAnimState::JumpRise => {
                l[SPINE].rotation.x = -0.10;
                l[THIGH_L].rotation.x = 0.68;
                l[SHIN_L].rotation.x = -0.85;
                l[THIGH_R].rotation.x = -0.24;
                l[SHIN_R].rotation.x = -0.22;
                l[UPPER_ARM_L].rotation = Vec3::new(1.15, 0.0, -0.35);
                l[UPPER_ARM_R].rotation = Vec3::new(0.45, 0.0, 0.32);
                l[FOREARM_L].rotation.x = 0.65;
                l[FOREARM_R].rotation.x = 0.65;
            }
            HumanoidAnimState::DoubleJumpFlip => {
                // Full forward tuck somersault driven by state_time
                let flip = (st * 12.5).min(TAU);
                l[HIPS].rotation.x = -flip;
                l[SPINE].rotation.x = -0.48;
                l[CHEST].rotation.x = -0.42;
                l[THIGH_L].rotation.x = 1.25;
                l[SHIN_L].rotation.x = -1.55;
                l[THIGH_R].rotation.x = 1.20;
                l[SHIN_R].rotation.x = -1.50;
                l[UPPER_ARM_L].rotation = Vec3::new(0.95, 0.0, -0.28);
                l[UPPER_ARM_R].rotation = Vec3::new(0.95, 0.0, 0.28);
                l[FOREARM_L].rotation.x = 1.1;
                l[FOREARM_R].rotation.x = 1.1;
            }
            HumanoidAnimState::AirFall => {
                let speed_factor = ((-params.velocity_y - 4.0) / 14.0).clamp(0.0, 1.0);
                let flail = (st * (6.0 + speed_factor * 7.0)).sin() * (0.18 + speed_factor * 0.25);
                l[SPINE].rotation.x = -0.15 - speed_factor * 0.22;
                l[HEAD].rotation.x = -0.20;
                l[THIGH_L].rotation.x = 0.42 + flail * 0.6;
                l[SHIN_L].rotation.x = -0.75;
                l[THIGH_R].rotation.x = 0.18 - flail * 0.6;
                l[SHIN_R].rotation.x = -0.45;
                l[UPPER_ARM_L].rotation = Vec3::new(0.75 + flail, 0.0, -0.75 - speed_factor * 0.35);
                l[UPPER_ARM_R].rotation = Vec3::new(0.75 - flail, 0.0, 0.75 + speed_factor * 0.35);
                l[FOREARM_L].rotation.x = 0.65;
                l[FOREARM_R].rotation.x = 0.65;
            }
            HumanoidAnimState::WallSlide => {
                l[HIPS].rotation.y = 0.24;
                l[SPINE].rotation.x = 0.08;
                l[UPPER_ARM_L].rotation = Vec3::new(1.35, 0.0, -0.45);
                l[FOREARM_L].rotation.x = 0.85;
                l[UPPER_ARM_R].rotation = Vec3::new(-0.25, 0.0, 0.45);
                l[FOREARM_R].rotation.x = 0.55;
                l[THIGH_L].rotation.x = 0.55;
                l[SHIN_L].rotation.x = -0.95;
                l[THIGH_R].rotation.x = 0.15;
                l[SHIN_R].rotation.x = -0.35;
            }
            HumanoidAnimState::Mantle => {
                let p = (st / 0.28).clamp(0.0, 1.0);
                l[HIPS].position.y += (1.0 - p) * -0.18;
                l[SPINE].rotation.x = -0.55 * (1.0 - p * 0.6);
                l[UPPER_ARM_L].rotation = Vec3::new(1.5 - p * 1.1, 0.0, -0.25);
                l[UPPER_ARM_R].rotation = Vec3::new(1.5 - p * 1.1, 0.0, 0.25);
                l[FOREARM_L].rotation.x = 0.7;
                l[FOREARM_R].rotation.x = 0.7;
                l[THIGH_L].rotation.x = 1.05 * (1.0 - p * 0.5);
                l[SHIN_L].rotation.x = -1.35 * (1.0 - p * 0.5);
            }
            HumanoidAnimState::HardLanding => {
                l[HIPS].position.y -= 0.36;
                l[SPINE].rotation.x = -0.62;
                l[CHEST].rotation.x = -0.30;
                l[HEAD].rotation.x = 0.35;
                l[THIGH_L].rotation.x = 0.95;
                l[SHIN_L].rotation.x = -1.45;
                l[THIGH_R].rotation.x = -0.18;
                l[SHIN_R].rotation.x = -1.15;
                l[UPPER_ARM_L].rotation = Vec3::new(0.85, 0.0, -0.38);
                l[UPPER_ARM_R].rotation = Vec3::new(0.35, 0.0, 0.45);
                l[FOREARM_L].rotation.x = 0.45;
                l[FOREARM_R].rotation.x = 0.75;
            }
            HumanoidAnimState::TacticalRoll => {
                let p = (st / 0.38).clamp(0.0, 1.0);
                l[HIPS].position.y -= (p * PI).sin() * 0.36;
                l[HIPS].rotation.x = -p * TAU;
                l[HIPS].rotation.z = 0.22;
                l[SPINE].rotation.x = -0.65;
                l[THIGH_L].rotation.x = 1.35;
                l[SHIN_L].rotation.x = -1.65;
                l[THIGH_R].rotation.x = 1.35;
                l[SHIN_R].rotation.x = -1.65;
                l[UPPER_ARM_L].rotation = Vec3::new(1.0, 0.0, -0.2);
                l[UPPER_ARM_R].rotation = Vec3::new(1.0, 0.0, 0.2);
                l[FOREARM_L].rotation.x = 1.25;
                l[FOREARM_R].rotation.x = 1.25;
            }
            HumanoidAnimState::Dash => {
                l[HIPS].position.y -= 0.14;
                l[SPINE].rotation.x = -0.45;
                l[CHEST].rotation.x = -0.25;
                l[HEAD].rotation.x = 0.45;
                l[THIGH_L].rotation.x = 0.58;
                l[SHIN_L].rotation.x = -0.52;
                l[THIGH_R].rotation.x = -0.62;
                l[SHIN_R].rotation.x = -0.35;
                l[UPPER_ARM_L].rotation = Vec3::new(-0.78, 0.0, -0.24);
                l[UPPER_ARM_R].rotation = Vec3::new(-0.62, 0.0, 0.24);
            }
            HumanoidAnimState::Stagger => {
                let wobble = (st * 18.0).sin() * 0.14;
                l[SPINE].rotation.x = 0.35;
                l[CHEST].rotation.z = wobble;
                l[HEAD].rotation.x = 0.38;
                l[UPPER_ARM_L].rotation = Vec3::new(0.45, 0.0, -0.65);
                l[UPPER_ARM_R].rotation = Vec3::new(0.45, 0.0, 0.65);
                l[THIGH_L].rotation.x = 0.22;
                l[SHIN_L].rotation.x = -0.35;
            }
            HumanoidAnimState::Swim => {
                let stroke = ph.sin();
                l[HIPS].rotation.x = -0.78;
                l[HEAD].rotation.x = 0.65;
                l[THIGH_L].rotation.x = stroke * 0.48;
                l[THIGH_R].rotation.x = -stroke * 0.48;
                l[SHIN_L].rotation.x = -0.42;
                l[SHIN_R].rotation.x = -0.42;
                l[UPPER_ARM_L].rotation = Vec3::new(1.1 + stroke * 0.7, 0.0, -0.52);
                l[UPPER_ARM_R].rotation = Vec3::new(1.1 - stroke * 0.7, 0.0, 0.52);
            }
            HumanoidAnimState::RagdollCollapse | HumanoidAnimState::Dead => {
                let p = if params.state == HumanoidAnimState::RagdollCollapse {
                    (st / 0.45).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let ease = 1.0 - (1.0 - p) * (1.0 - p);
                l[HIPS].position.y -= 0.74 * ease;
                l[HIPS].rotation.x = FRAC_PI_2 * ease;
                l[HIPS].rotation.z = 0.28 * ease;
                l[SPINE].rotation.x = 0.22 * ease;
                l[THIGH_L].rotation = Vec3::new(0.28 * ease, 0.0, -0.26 * ease);
                l[THIGH_R].rotation = Vec3::new(-0.18 * ease, 0.0, 0.32 * ease);
                l[SHIN_L].rotation.x = -0.42 * ease;
                l[SHIN_R].rotation.x = -0.25 * ease;
                l[UPPER_ARM_L].rotation = Vec3::new(0.45 * ease, 0.0, -0.95 * ease);
                l[UPPER_ARM_R].rotation = Vec3::new(0.25 * ease, 0.0, 1.05 * ease);
                l[FOREARM_L].rotation.x = 0.35 * ease;
                l[FOREARM_R].rotation.x = 0.55 * ease;
            }
        }
    }

    fn apply_upper_body_action(&self, pose: &mut BonePose, action: UpperBodyAction) {
        use humanoid_bones::*;
        if pose.locals.len() <= FOREARM_R {
            return;
        }
        match action {
            UpperBodyAction::None => {}
            UpperBodyAction::AimRifle { pitch, recoil } => {
                let mut upper = pose.clone();
                let l = &mut upper.locals;
                l[CHEST].rotation.y = -0.18;
                l[UPPER_ARM_R].rotation = Vec3::new(1.38 + pitch + recoil * 0.35, -0.10, 0.05);
                l[FOREARM_R].rotation = Vec3::new(0.22 + recoil * 0.2, 0.0, 0.0);
                l[UPPER_ARM_L].rotation = Vec3::new(1.18 + pitch + recoil * 0.2, 0.38, -0.18);
                l[FOREARM_L].rotation = Vec3::new(0.78, 0.0, 0.0);
                l[HEAD].rotation.x = pitch * 0.7;
                pose.blend_subset(
                    &upper,
                    &[CHEST, UPPER_ARM_L, FOREARM_L, UPPER_ARM_R, FOREARM_R, HEAD],
                    0.85,
                );
            }
            UpperBodyAction::MeleeWindup { progress } => {
                let p = progress.clamp(0.0, 1.0);
                let mut upper = pose.clone();
                let l = &mut upper.locals;
                l[SPINE].rotation.y = -0.42 * p;
                l[CHEST].rotation.y = -0.45 * p;
                l[UPPER_ARM_R].rotation = Vec3::new(1.65 * p, -0.35 * p, 0.72 * p);
                l[FOREARM_R].rotation.x = 0.95 * p;
                l[UPPER_ARM_L].rotation = Vec3::new(0.85 * p, 0.25 * p, -0.25);
                pose.blend_subset(&upper, UPPER_BODY_INDICES, 0.9);
            }
            UpperBodyAction::MeleeSlash { progress } => {
                let p = progress.clamp(0.0, 1.0);
                let mut upper = pose.clone();
                let l = &mut upper.locals;
                let yaw_sweep = -0.75 + p * 1.65;
                l[SPINE].rotation.y = yaw_sweep * 0.55;
                l[CHEST].rotation.y = yaw_sweep * 0.65;
                l[CHEST].rotation.x = -0.28;
                l[UPPER_ARM_R].rotation = Vec3::new(1.42 - p * 0.95, 0.45, 0.25 - p * 0.85);
                l[FOREARM_R].rotation.x = 0.28;
                pose.blend_subset(&upper, UPPER_BODY_INDICES, 0.95);
            }
            UpperBodyAction::GroundSlamWindup { progress } => {
                let p = progress.clamp(0.0, 1.0);
                let mut upper = pose.clone();
                let l = &mut upper.locals;
                l[SPINE].rotation.x = 0.28 * p;
                l[CHEST].rotation.x = 0.22 * p;
                l[UPPER_ARM_L].rotation = Vec3::new(2.35 * p, 0.0, -0.22);
                l[UPPER_ARM_R].rotation = Vec3::new(2.35 * p, 0.0, 0.22);
                l[FOREARM_L].rotation.x = 0.35;
                l[FOREARM_R].rotation.x = 0.35;
                pose.blend_subset(&upper, UPPER_BODY_INDICES, 0.95);
            }
            UpperBodyAction::GroundSlamImpact { progress } => {
                let p = progress.clamp(0.0, 1.0);
                let mut upper = pose.clone();
                let l = &mut upper.locals;
                l[SPINE].rotation.x = -0.72 * (1.0 - p * 0.35);
                l[CHEST].rotation.x = -0.35;
                l[UPPER_ARM_L].rotation = Vec3::new(0.45, 0.0, -0.35);
                l[UPPER_ARM_R].rotation = Vec3::new(0.45, 0.0, 0.35);
                l[FOREARM_L].rotation.x = 0.4;
                l[FOREARM_R].rotation.x = 0.4;
                pose.blend_subset(&upper, UPPER_BODY_INDICES, 0.95);
            }
            UpperBodyAction::PulseCast { progress } => {
                let p = progress.clamp(0.0, 1.0);
                let expand = (p * PI).sin();
                let mut upper = pose.clone();
                let l = &mut upper.locals;
                l[CHEST].rotation.x = -0.18 * expand;
                l[UPPER_ARM_L].rotation = Vec3::new(0.85, 0.0, -1.25 * expand);
                l[UPPER_ARM_R].rotation = Vec3::new(0.85, 0.0, 1.25 * expand);
                pose.blend_subset(&upper, UPPER_BODY_INDICES, 0.85);
            }
        }
    }
}

/// Extracts YXZ Euler angles `(rx, ry, rz)` from an orthonormal right-handed basis `(right, up, back)`.
pub fn euler_yxz_from_basis(right: Vec3, up: Vec3, back: Vec3) -> Vec3 {
    let sin_x = (-back.y).clamp(-1.0, 1.0);
    let rx = sin_x.asin();
    if back.y.abs() < 0.9995 {
        let ry = back.x.atan2(back.z);
        let rz = right.y.atan2(up.y);
        Vec3::new(rx, ry, rz)
    } else {
        let ry = (-right.z).atan2(right.x);
        Vec3::new(rx, ry, 0.0)
    }
}
