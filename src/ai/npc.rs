use crate::animation::UpperBodyAction;
use crate::math::Vec3;
use crate::physics::{raycast_colliders_3d, MotorInput, Ray3D, Shape3D};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
    Player,
    Friendly,
    Hostile,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundEvent {
    pub position: Vec3,
    pub radius: f32,
    pub team: Team,
    pub priority: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertLevel {
    Unaware,
    Suspicious,
    Alert,
    Searching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcRole {
    FriendlyScout,
    Striker,
    Sentinel,
    Warden,
    Boss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcActionState {
    Patrol,
    IdleLook,
    Investigate,
    Approach,
    Flank,
    StrafeCombat,
    RetreatCover,
    TelegraphAttack,
    ExecuteAttack,
    RecoverAttack,
    FriendlyAssist,
    Staggered,
    DeadRagdoll,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NpcPerceptionConfig {
    pub vision_range: f32,
    /// Cosine of half-FOV angle (e.g. `0.35` ~ 140 deg cone).
    pub fov_cos: f32,
    pub proximity_sense_dist: f32,
    pub hearing_mult: f32,
    pub alert_fill_rate: f32,
    pub alert_decay_rate: f32,
    pub callout_radius: f32,
}

impl NpcPerceptionConfig {
    pub fn for_role(role: NpcRole) -> Self {
        match role {
            NpcRole::FriendlyScout => Self {
                vision_range: 20.0,
                fov_cos: 0.15,
                proximity_sense_dist: 5.0,
                hearing_mult: 1.0,
                alert_fill_rate: 4.0,
                alert_decay_rate: 0.35,
                callout_radius: 14.0,
            },
            NpcRole::Striker => Self {
                vision_range: 17.5,
                fov_cos: 0.32,
                proximity_sense_dist: 3.8,
                hearing_mult: 1.15,
                alert_fill_rate: 2.2,
                alert_decay_rate: 0.18,
                callout_radius: 13.0,
            },
            NpcRole::Sentinel => Self {
                vision_range: 22.0,
                fov_cos: 0.38,
                proximity_sense_dist: 3.5,
                hearing_mult: 1.1,
                alert_fill_rate: 2.0,
                alert_decay_rate: 0.16,
                callout_radius: 15.0,
            },
            NpcRole::Warden => Self {
                vision_range: 18.0,
                fov_cos: 0.28,
                proximity_sense_dist: 4.5,
                hearing_mult: 0.95,
                alert_fill_rate: 1.8,
                alert_decay_rate: 0.15,
                callout_radius: 16.0,
            },
            NpcRole::Boss => Self {
                vision_range: 34.0,
                fov_cos: -1.0, // Full 360 arena awareness once activated
                proximity_sense_dist: 8.0,
                hearing_mult: 1.25,
                alert_fill_rate: 4.0,
                alert_decay_rate: 0.10,
                callout_radius: 24.0,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct NpcDecision {
    pub motor_input: MotorInput,
    pub desired_yaw: f32,
    pub look_target: Vec3,
    pub fire_projectile: Option<Vec3>,
    pub melee_strike: bool,
    pub ground_slam: bool,
    pub broadcast_alert: Option<Vec3>,
    pub upper_action: UpperBodyAction,
}

impl Default for NpcDecision {
    fn default() -> Self {
        Self {
            motor_input: MotorInput::default(),
            desired_yaw: 0.0,
            look_target: Vec3::ZERO,
            fire_projectile: None,
            melee_strike: false,
            ground_slam: false,
            broadcast_alert: None,
            upper_action: UpperBodyAction::None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NpcBrain {
    pub role: NpcRole,
    pub team: Team,
    pub alert: AlertLevel,
    pub awareness: f32,
    pub action: NpcActionState,
    pub action_timer: f32,
    pub waypoints: Vec<Vec3>,
    pub waypoint_idx: usize,
    pub waypoint_pause: f32,
    pub last_known_target: Option<Vec3>,
    pub search_timer: f32,
    pub strafe_sign: f32,
    pub strafe_switch_timer: f32,
    pub attack_cooldown: f32,
    pub called_allies: bool,
    pub has_los: bool,
    pub look_target: Vec3,
    pub perception: NpcPerceptionConfig,
    attack_fired_in_state: bool,
}

impl NpcBrain {
    pub fn new(role: NpcRole, team: Team, waypoints: Vec<Vec3>) -> Self {
        let initial_target = waypoints.first().copied().unwrap_or(Vec3::ZERO);
        Self {
            role,
            team,
            alert: AlertLevel::Unaware,
            awareness: 0.0,
            action: if role == NpcRole::FriendlyScout {
                NpcActionState::FriendlyAssist
            } else {
                NpcActionState::Patrol
            },
            action_timer: 0.0,
            waypoints,
            waypoint_idx: 0,
            waypoint_pause: 0.0,
            last_known_target: None,
            search_timer: 0.0,
            strafe_sign: 1.0,
            strafe_switch_timer: 2.2,
            attack_cooldown: 0.6,
            called_allies: false,
            has_los: false,
            look_target: initial_target,
            perception: NpcPerceptionConfig::for_role(role),
            attack_fired_in_state: false,
        }
    }

    pub fn receive_ally_callout(&mut self, target_pos: Vec3) {
        if self.action == NpcActionState::DeadRagdoll {
            return;
        }
        self.awareness = 1.0;
        self.alert = AlertLevel::Alert;
        self.last_known_target = Some(target_pos);
        self.search_timer = 7.0;
        self.called_allies = true;
    }

    /// Evaluates sensory inputs, combat tactics, obstacle whiskers, cliff edges, and boids separation.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &mut self,
        self_pos: Vec3,
        self_yaw: f32,
        is_grounded: bool,
        hp_ratio: f32,
        target: Option<(Vec3, bool)>,
        focus_look: Option<Vec3>,
        ally_positions: &[Vec3],
        sounds: &[SoundEvent],
        obstacles: &[(Vec3, Shape3D)],
        dt: f32,
    ) -> NpcDecision {
        let mut decision = NpcDecision::default();
        decision.desired_yaw = self_yaw;
        decision.look_target = self.look_target;

        if self.action == NpcActionState::DeadRagdoll {
            return decision;
        }

        let dt = dt.clamp(0.0, 0.1);
        self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        self.strafe_switch_timer -= dt;
        if self.strafe_switch_timer <= 0.0 {
            self.strafe_switch_timer = 1.8 + (self_pos.x.abs() * 0.17).fract() * 1.4;
            self.strafe_sign = -self.strafe_sign;
        }

        // 1. Vision & LOS sensor
        let fwd_dir = Vec3::new(-self_yaw.sin(), 0.0, -self_yaw.cos()).normalized();
        let eye_pos = self_pos + Vec3::new(0.0, 0.65, 0.0);
        let mut visible_target: Option<(Vec3, f32)> = None;

        if let Some((tgt_pos, tgt_crouching)) = target {
            let to_tgt = tgt_pos - self_pos;
            let dist = to_tgt.length();
            let eff_range = if tgt_crouching {
                self.perception.vision_range * 0.72
            } else {
                self.perception.vision_range
            };
            if dist <= eff_range {
                let to_xz = Vec3::new(to_tgt.x, 0.0, to_tgt.z).normalized();
                let in_cone =
                    dist <= self.perception.proximity_sense_dist || fwd_dir.dot(to_xz) >= self.perception.fov_cos;
                if in_cone {
                    let ray_dir = ((tgt_pos + Vec3::new(0.0, 0.25, 0.0)) - eye_pos).normalized();
                    let los_clear = if dist > 0.6 {
                        raycast_colliders_3d(Ray3D::new(eye_pos, ray_dir), dist - 0.55, obstacles)
                            .is_none()
                    } else {
                        true
                    };
                    if los_clear {
                        visible_target = Some((tgt_pos, dist));
                    }
                }
            }
        }

        self.has_los = visible_target.is_some();

        // 2. Hearing sensor
        let mut heard_sound: Option<(Vec3, f32)> = None;
        for ev in sounds {
            let hostile_sound = match self.team {
                Team::Hostile => ev.team != Team::Hostile,
                Team::Friendly | Team::Player => ev.team == Team::Hostile,
            };
            if !hostile_sound {
                continue;
            }
            let d = self_pos.distance_to(ev.position);
            let hear_r = ev.radius * self.perception.hearing_mult;
            if d <= hear_r {
                let urgency = ((1.0 - d / hear_r.max(0.1)) * ev.priority).max(0.25);
                if heard_sound.map(|h| urgency > h.1).unwrap_or(true) {
                    heard_sound = Some((ev.position, urgency));
                }
            }
        }

        // 3. Awareness state transitions
        if let Some((vpos, dist)) = visible_target {
            let crouching = target.map(|t| t.1).unwrap_or(false);
            let proximity_boost = if dist < 6.0 { 2.2 } else { 1.0 };
            let stealth_mult = if crouching { 0.55 } else { 1.0 };
            self.awareness = (self.awareness
                + self.perception.alert_fill_rate * proximity_boost * stealth_mult * dt)
                .min(1.0);
            self.last_known_target = Some(vpos);
            self.search_timer = 7.0;
            if self.awareness >= 0.72 || dist <= self.perception.proximity_sense_dist {
                self.alert = AlertLevel::Alert;
                self.awareness = 1.0;
                if !self.called_allies {
                    self.called_allies = true;
                    decision.broadcast_alert = Some(vpos);
                }
            } else {
                self.alert = AlertLevel::Suspicious;
            }
        } else {
            if let Some((spos, urgency)) = heard_sound {
                self.awareness = (self.awareness + 0.55 * urgency).min(1.0);
                self.last_known_target = Some(spos);
                self.search_timer = 6.0;
                if self.alert == AlertLevel::Unaware {
                    self.alert = AlertLevel::Suspicious;
                }
                if self.awareness >= 0.9 {
                    self.alert = AlertLevel::Alert;
                }
            } else {
                if self.alert == AlertLevel::Alert {
                    self.search_timer -= dt;
                    if self.search_timer <= 4.0 {
                        self.alert = AlertLevel::Searching;
                    }
                } else if self.alert == AlertLevel::Searching {
                    self.search_timer -= dt;
                    if self.search_timer <= 0.0 {
                        self.alert = AlertLevel::Unaware;
                        self.awareness = 0.25;
                        self.called_allies = false;
                        self.last_known_target = None;
                    }
                } else {
                    self.awareness = (self.awareness - self.perception.alert_decay_rate * dt).max(0.0);
                    if self.awareness <= 0.05 {
                        self.alert = AlertLevel::Unaware;
                    }
                }
            }
        }

        // Handle staggered lock
        if self.action == NpcActionState::Staggered {
            self.action_timer -= dt;
            if self.action_timer > 0.0 {
                return decision;
            }
            self.action = if self.alert == AlertLevel::Alert {
                NpcActionState::Approach
            } else {
                NpcActionState::Patrol
            };
        }

        // 4. Ongoing committed attack phases (Telegraph -> Execute -> Recover)
        if matches!(
            self.action,
            NpcActionState::TelegraphAttack
                | NpcActionState::ExecuteAttack
                | NpcActionState::RecoverAttack
        ) {
            return self.step_attack_cycle(
                self_pos,
                self_yaw,
                hp_ratio,
                visible_target.map(|v| v.0).or(self.last_known_target),
                dt,
            );
        }

        // 5. Friendly Scout behavior
        if self.role == NpcRole::FriendlyScout {
            self.action = NpcActionState::FriendlyAssist;
            let anchor = self.waypoints.first().copied().unwrap_or(self_pos);
            let look_at = visible_target
                .map(|v| v.0)
                .or(focus_look)
                .unwrap_or(anchor + Vec3::FORWARD * 4.0);
            self.look_target = look_at;
            decision.look_target = look_at;

            let to_look = Vec3::new(look_at.x - self_pos.x, 0.0, look_at.z - self_pos.z);
            if to_look.length_squared() > 1e-4 {
                let dir_l = to_look.normalized();
                decision.desired_yaw = (-dir_l.x).atan2(-dir_l.z);
            }

            // Stay near guard anchor while stepping gently around obstacles
            let to_anchor = Vec3::new(anchor.x - self_pos.x, 0.0, anchor.z - self_pos.z);
            if to_anchor.length() > 1.8 {
                let (steered, jump) = self.steer_with_avoidance(
                    self_pos,
                    to_anchor.normalized(),
                    ally_positions,
                    obstacles,
                    is_grounded,
                );
                decision.motor_input.wish_dir = steered;
                decision.motor_input.jump_pressed = jump;
            }

            if let Some((hostile_pos, dist)) = visible_target {
                if dist < 17.5 {
                    let pitch = ((hostile_pos.y - self_pos.y) / dist.max(1.0)).clamp(-0.6, 0.6);
                    decision.upper_action = UpperBodyAction::AimRifle { pitch, recoil: 0.0 };
                    if self.attack_cooldown <= 0.0 {
                        self.attack_cooldown = 0.85;
                        let aim_dir = ((hostile_pos + Vec3::new(0.0, 0.2, 0.0)) - eye_pos).normalized();
                        decision.fire_projectile = Some(aim_dir);
                        decision.upper_action = UpperBodyAction::AimRifle { pitch, recoil: 1.0 };
                    }
                }
            }
            decision.motor_input.facing_yaw = decision.desired_yaw;
            return decision;
        }

        // 6. Hostile combat / search / patrol selection
        let mut raw_move_dir = Vec3::ZERO;
        let mut want_sprint = false;

        if self.alert == AlertLevel::Alert {
            if let Some((tpos, dist)) = visible_target {
                self.look_target = tpos;
                decision.look_target = tpos;
                let to_t = Vec3::new(tpos.x - self_pos.x, 0.0, tpos.z - self_pos.z);
                let dir_xz = if to_t.length_squared() > 1e-4 {
                    to_t.normalized()
                } else {
                    fwd_dir
                };
                decision.desired_yaw = (-dir_xz.x).atan2(-dir_xz.z);
                let right_xz = Vec3::new(-dir_xz.z, 0.0, dir_xz.x);

                match self.role {
                    NpcRole::Striker => {
                        if dist <= 2.35 && self.attack_cooldown <= 0.0 {
                            self.begin_attack(0.34);
                            let mut d = self.step_attack_cycle(self_pos, decision.desired_yaw, hp_ratio, Some(tpos), 0.0);
                            d.broadcast_alert = decision.broadcast_alert;
                            return d;
                        } else if dist > 5.0 {
                            self.action = NpcActionState::Flank;
                            want_sprint = true;
                            raw_move_dir = (dir_xz + right_xz * (self.strafe_sign * 0.42)).normalized();
                        } else {
                            self.action = NpcActionState::Approach;
                            want_sprint = true;
                            raw_move_dir = (dir_xz + right_xz * (self.strafe_sign * 0.25)).normalized();
                        }
                    }
                    NpcRole::Sentinel => {
                        let pitch = ((tpos.y - self_pos.y) / dist.max(1.0)).clamp(-0.6, 0.6);
                        decision.upper_action = UpperBodyAction::AimRifle { pitch, recoil: 0.0 };
                        if dist <= 16.5 && self.attack_cooldown <= 0.0 {
                            self.begin_attack(0.40);
                            let mut d = self.step_attack_cycle(self_pos, decision.desired_yaw, hp_ratio, Some(tpos), 0.0);
                            d.broadcast_alert = decision.broadcast_alert;
                            return d;
                        } else if dist < 4.8 {
                            self.action = NpcActionState::RetreatCover;
                            raw_move_dir = (-dir_xz + right_xz * (self.strafe_sign * 0.55)).normalized();
                        } else if dist > 13.0 {
                            self.action = NpcActionState::Approach;
                            want_sprint = dist > 16.0;
                            raw_move_dir = (dir_xz + right_xz * (self.strafe_sign * 0.3)).normalized();
                        } else {
                            self.action = NpcActionState::StrafeCombat;
                            raw_move_dir = right_xz * self.strafe_sign;
                        }
                    }
                    NpcRole::Warden => {
                        if dist <= 3.7 && self.attack_cooldown <= 0.0 {
                            self.begin_attack(0.62);
                            let mut d = self.step_attack_cycle(self_pos, decision.desired_yaw, hp_ratio, Some(tpos), 0.0);
                            d.broadcast_alert = decision.broadcast_alert;
                            return d;
                        } else {
                            self.action = NpcActionState::Approach;
                            want_sprint = dist > 7.5;
                            raw_move_dir = dir_xz;
                        }
                    }
                    NpcRole::Boss => {
                        let phase_two = hp_ratio <= 0.5;
                        if dist <= 3.9 && self.attack_cooldown <= 0.0 {
                            self.begin_attack(if phase_two { 0.42 } else { 0.55 });
                            let mut d = self.step_attack_cycle(self_pos, decision.desired_yaw, hp_ratio, Some(tpos), 0.0);
                            d.broadcast_alert = decision.broadcast_alert;
                            return d;
                        } else if self.attack_cooldown <= 0.0 {
                            self.begin_attack(if phase_two { 0.36 } else { 0.48 });
                            let mut d = self.step_attack_cycle(self_pos, decision.desired_yaw, hp_ratio, Some(tpos), 0.0);
                            d.broadcast_alert = decision.broadcast_alert;
                            return d;
                        } else {
                            self.action = NpcActionState::StrafeCombat;
                            want_sprint = phase_two && dist > 6.0;
                            raw_move_dir = (dir_xz * if dist > 5.0 { 0.85 } else { 0.2 }
                                + right_xz * (self.strafe_sign * 0.65))
                                .normalized();
                        }
                    }
                    NpcRole::FriendlyScout => {}
                }
            } else if let Some(last_pos) = self.last_known_target {
                self.action = NpcActionState::Investigate;
                self.look_target = last_pos;
                decision.look_target = last_pos;
                let to_last = Vec3::new(last_pos.x - self_pos.x, 0.0, last_pos.z - self_pos.z);
                if to_last.length() > 1.1 {
                    raw_move_dir = to_last.normalized();
                    want_sprint = true;
                    decision.desired_yaw = (-raw_move_dir.x).atan2(-raw_move_dir.z);
                }
            }
        } else if matches!(self.alert, AlertLevel::Suspicious | AlertLevel::Searching) {
            if let Some(last_pos) = self.last_known_target {
                self.action = NpcActionState::Investigate;
                self.look_target = last_pos;
                decision.look_target = last_pos;
                let to_last = Vec3::new(last_pos.x - self_pos.x, 0.0, last_pos.z - self_pos.z);
                if to_last.length() > 1.3 {
                    raw_move_dir = to_last.normalized();
                    decision.desired_yaw = (-raw_move_dir.x).atan2(-raw_move_dir.z);
                } else {
                    self.action = NpcActionState::IdleLook;
                    decision.desired_yaw = self_yaw + (dt * 1.4);
                }
            }
        } else if !self.waypoints.is_empty() {
            if self.waypoint_pause > 0.0 {
                self.waypoint_pause -= dt;
                self.action = NpcActionState::IdleLook;
            } else {
                self.action = NpcActionState::Patrol;
                let wp = self.waypoints[self.waypoint_idx % self.waypoints.len()];
                self.look_target = wp;
                decision.look_target = wp;
                let to_wp = Vec3::new(wp.x - self_pos.x, 0.0, wp.z - self_pos.z);
                if to_wp.length() <= 0.85 {
                    self.waypoint_idx = (self.waypoint_idx + 1) % self.waypoints.len();
                    self.waypoint_pause = 0.85;
                } else {
                    raw_move_dir = to_wp.normalized();
                    decision.desired_yaw = (-raw_move_dir.x).atan2(-raw_move_dir.z);
                }
            }
        }

        // 7. Apply whisker obstacle avoidance + cliff edge check + boids separation
        if raw_move_dir.length_squared() > 1e-4 {
            let (steered, jump) = self.steer_with_avoidance(
                self_pos,
                raw_move_dir,
                ally_positions,
                obstacles,
                is_grounded,
            );
            decision.motor_input.wish_dir = steered;
            decision.motor_input.jump_pressed = jump;
            decision.motor_input.sprint = want_sprint;
        }
        decision.motor_input.facing_yaw = decision.desired_yaw;

        decision
    }

    fn begin_attack(&mut self, windup_secs: f32) {
        self.action = NpcActionState::TelegraphAttack;
        self.action_timer = windup_secs;
        self.attack_fired_in_state = false;
    }

    fn step_attack_cycle(
        &mut self,
        self_pos: Vec3,
        desired_yaw: f32,
        hp_ratio: f32,
        target_pos: Option<Vec3>,
        dt: f32,
    ) -> NpcDecision {
        let mut decision = NpcDecision::default();
        decision.desired_yaw = desired_yaw;
        if let Some(tp) = target_pos {
            self.look_target = tp;
            let to_t = Vec3::new(tp.x - self_pos.x, 0.0, tp.z - self_pos.z);
            if to_t.length_squared() > 1e-4 {
                let d = to_t.normalized();
                decision.desired_yaw = (-d.x).atan2(-d.z);
            }
        }
        decision.look_target = self.look_target;
        decision.motor_input.facing_yaw = decision.desired_yaw;

        self.action_timer -= dt;
        let eye_pos = self_pos + Vec3::new(0.0, 0.6, 0.0);
        let fwd = Vec3::new(-decision.desired_yaw.sin(), 0.0, -decision.desired_yaw.cos()).normalized();
        let phase_two = self.role == NpcRole::Boss && hp_ratio <= 0.5;

        match self.action {
            NpcActionState::TelegraphAttack => {
                let progress = match self.role {
                    NpcRole::Striker => 1.0 - (self.action_timer / 0.34).clamp(0.0, 1.0),
                    NpcRole::Sentinel => 1.0 - (self.action_timer / 0.40).clamp(0.0, 1.0),
                    NpcRole::Warden => 1.0 - (self.action_timer / 0.62).clamp(0.0, 1.0),
                    _ => 1.0 - (self.action_timer / 0.48).clamp(0.0, 1.0),
                };
                decision.upper_action = match self.role {
                    NpcRole::Striker => UpperBodyAction::MeleeWindup { progress },
                    NpcRole::Warden | NpcRole::Boss => {
                        UpperBodyAction::GroundSlamWindup { progress }
                    }
                    NpcRole::Sentinel | NpcRole::FriendlyScout => {
                        let aim_pitch = ((self.look_target.y - self_pos.y)
                            / self_pos.distance_to(self.look_target).max(1.0))
                        .clamp(-0.6, 0.6);
                        UpperBodyAction::AimRifle {
                            pitch: aim_pitch,
                            recoil: 0.0,
                        }
                    }
                };
                if self.action_timer <= 0.0 {
                    self.action = NpcActionState::ExecuteAttack;
                    self.action_timer = match self.role {
                        NpcRole::Striker => 0.24,
                        NpcRole::Sentinel => 0.16,
                        NpcRole::Warden => 0.28,
                        NpcRole::Boss => 0.26,
                        NpcRole::FriendlyScout => 0.16,
                    };
                    self.attack_fired_in_state = false;
                }
            }
            NpcActionState::ExecuteAttack => {
                let dist = self_pos.distance_to(self.look_target);
                match self.role {
                    NpcRole::Striker => {
                        let p = 1.0 - (self.action_timer / 0.24).clamp(0.0, 1.0);
                        decision.upper_action = UpperBodyAction::MeleeSlash { progress: p };
                        decision.motor_input.wish_dir = fwd;
                        decision.motor_input.sprint = true;
                        if !self.attack_fired_in_state {
                            self.attack_fired_in_state = true;
                            decision.melee_strike = true;
                        }
                    }
                    NpcRole::Sentinel => {
                        let aim_pitch = ((self.look_target.y - self_pos.y) / dist.max(1.0)).clamp(-0.6, 0.6);
                        decision.upper_action = UpperBodyAction::AimRifle {
                            pitch: aim_pitch,
                            recoil: 1.0,
                        };
                        if !self.attack_fired_in_state {
                            self.attack_fired_in_state = true;
                            let dir = ((self.look_target + Vec3::new(0.0, 0.2, 0.0)) - eye_pos).normalized();
                            decision.fire_projectile = Some(dir);
                        }
                    }
                    NpcRole::Warden => {
                        let p = 1.0 - (self.action_timer / 0.28).clamp(0.0, 1.0);
                        decision.upper_action = UpperBodyAction::GroundSlamImpact { progress: p };
                        if !self.attack_fired_in_state {
                            self.attack_fired_in_state = true;
                            decision.ground_slam = true;
                        }
                    }
                    NpcRole::Boss => {
                        let p = 1.0 - (self.action_timer / 0.26).clamp(0.0, 1.0);
                        if dist <= 4.3 {
                            decision.upper_action = UpperBodyAction::GroundSlamImpact { progress: p };
                            if !self.attack_fired_in_state {
                                self.attack_fired_in_state = true;
                                decision.ground_slam = true;
                            }
                        } else {
                            let aim_pitch = ((self.look_target.y - self_pos.y) / dist.max(1.0)).clamp(-0.6, 0.6);
                            decision.upper_action = UpperBodyAction::AimRifle {
                                pitch: aim_pitch,
                                recoil: 0.9,
                            };
                            if !self.attack_fired_in_state {
                                self.attack_fired_in_state = true;
                                let dir =
                                    ((self.look_target + Vec3::new(0.0, 0.25, 0.0)) - eye_pos).normalized();
                                decision.fire_projectile = Some(dir);
                            }
                        }
                    }
                    NpcRole::FriendlyScout => {}
                }

                if self.action_timer <= 0.0 {
                    self.action = NpcActionState::RecoverAttack;
                    self.action_timer = match self.role {
                        NpcRole::Striker => 0.36,
                        NpcRole::Sentinel => 0.24,
                        NpcRole::Warden => 0.58,
                        NpcRole::Boss => {
                            if phase_two {
                                0.30
                            } else {
                                0.45
                            }
                        }
                        NpcRole::FriendlyScout => 0.20,
                    };
                    self.attack_cooldown = match self.role {
                        NpcRole::Striker => 0.95,
                        NpcRole::Sentinel => 1.25,
                        NpcRole::Warden => 1.75,
                        NpcRole::Boss => {
                            if phase_two {
                                1.05
                            } else {
                                1.55
                            }
                        }
                        NpcRole::FriendlyScout => 0.85,
                    };
                }
            }
            NpcActionState::RecoverAttack => {
                if self.action_timer <= 0.0 {
                    self.action = NpcActionState::Approach;
                }
            }
            _ => {}
        }

        decision
    }

    /// 3-whisker obstacle avoidance + forward cliff edge check + boids separation + low obstacle jump check.
    fn steer_with_avoidance(
        &self,
        self_pos: Vec3,
        desired_dir: Vec3,
        ally_positions: &[Vec3],
        obstacles: &[(Vec3, Shape3D)],
        is_grounded: bool,
    ) -> (Vec3, bool) {
        let dir = Vec3::new(desired_dir.x, 0.0, desired_dir.z).normalized();
        if dir.length_squared() < 1e-4 {
            return (Vec3::ZERO, false);
        }

        let waist = self_pos + Vec3::new(0.0, 0.15, 0.0);
        let head = self_pos + Vec3::new(0.0, 0.72, 0.0);
        let probe_dist = 1.75;
        let angle = 0.56f32; // ~32 deg

        let left_dir = rotate_y_xz(dir, angle);
        let right_dir = rotate_y_xz(dir, -angle);

        let hit_center = raycast_colliders_3d(Ray3D::new(waist, dir), probe_dist, obstacles);
        let hit_left = raycast_colliders_3d(Ray3D::new(waist, left_dir), probe_dist, obstacles);
        let hit_right = raycast_colliders_3d(Ray3D::new(waist, right_dir), probe_dist, obstacles);

        let mut steer = dir;
        let mut jump_over_low = false;

        if hit_center.is_some() {
            // Check if this is a low step/crate we can vault over
            if is_grounded && raycast_colliders_3d(Ray3D::new(head, dir), probe_dist, obstacles).is_none() {
                jump_over_low = true;
            }
            let side = match (hit_left, hit_right) {
                (None, Some(_)) => left_dir,
                (Some(_), None) => right_dir,
                (Some(hl), Some(hr)) => {
                    if hl.1 >= hr.1 {
                        left_dir
                    } else {
                        right_dir
                    }
                }
                (None, None) => {
                    if self.strafe_sign >= 0.0 {
                        left_dir
                    } else {
                        right_dir
                    }
                }
            };
            steer = (steer * 0.35 + side * 1.15).normalized();
        } else {
            if let Some((_, d, _)) = hit_left {
                steer += right_dir * ((probe_dist - d) / probe_dist) * 0.85;
            }
            if let Some((_, d, _)) = hit_right {
                steer += left_dir * ((probe_dist - d) / probe_dist) * 0.85;
            }
        }

        // Boids separation from nearby allies
        for &ap in ally_positions {
            let away = Vec3::new(self_pos.x - ap.x, 0.0, self_pos.z - ap.z);
            let d = away.length();
            if d > 0.05 && d < 2.2 {
                steer += (away / d) * ((2.2 - d) / 2.2) * 1.1;
            }
        }

        // Ground cliff-edge detection (avoid blindly stepping into lethal drops)
        if is_grounded && !jump_over_low {
            let check_pt = self_pos + steer.normalized() * 1.25 + Vec3::new(0.0, 0.2, 0.0);
            if raycast_colliders_3d(Ray3D::new(check_pt, Vec3::DOWN), 2.4, obstacles).is_none() {
                // Reverse/deflect away from cliff unless alternative angle has ground
                let alt_l = rotate_y_xz(dir, 1.3);
                let alt_r = rotate_y_xz(dir, -1.3);
                let l_safe = raycast_colliders_3d(
                    Ray3D::new(self_pos + alt_l * 1.25 + Vec3::new(0.0, 0.2, 0.0), Vec3::DOWN),
                    2.4,
                    obstacles,
                )
                .is_some();
                let r_safe = raycast_colliders_3d(
                    Ray3D::new(self_pos + alt_r * 1.25 + Vec3::new(0.0, 0.2, 0.0), Vec3::DOWN),
                    2.4,
                    obstacles,
                )
                .is_some();
                if l_safe {
                    steer = alt_l;
                } else if r_safe {
                    steer = alt_r;
                } else {
                    steer = -dir * 0.5;
                }
            }
        }

        (steer.normalized(), jump_over_low)
    }
}

#[inline]
fn rotate_y_xz(v: Vec3, rad: f32) -> Vec3 {
    let (s, c) = rad.sin_cos();
    Vec3::new(v.x * c + v.z * s, 0.0, -v.x * s + v.z * c).normalized()
}
