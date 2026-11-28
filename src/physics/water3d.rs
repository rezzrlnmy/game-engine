use crate::math::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Concentric damped wave ripple on a horizontal water surface.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaterRipple {
    pub origin_xz: Vec2,
    pub start_time: f32,
    pub amplitude: f32,
    pub speed: f32,
    pub wavelength: f32,
    pub decay: f32,
}

impl WaterRipple {
    #[inline]
    pub fn evaluate(&self, x: f32, z: f32, time: f32) -> f32 {
        let age = time - self.start_time;
        if age < 0.0 || age > 4.5 {
            return 0.0;
        }
        let dx = x - self.origin_xz.x;
        let dz = z - self.origin_xz.y;
        let dist = (dx * dx + dz * dz).sqrt();
        let front = self.speed * age;
        let band = dist - front;
        let spread = 1.6 + age * 0.9;
        let envelope = (-self.decay * age).exp() * (-(band * band) / spread).exp();
        self.amplitude * envelope * (band * TAU / self.wavelength.max(0.2)).sin()
    }
}

/// Output of evaluating Archimedes buoyancy and hydrodynamic drag for a body.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BuoyancyResult {
    pub submerged_fraction: f32,
    pub surface_y: f32,
    pub acceleration: Vec3,
    pub is_submerged: bool,
    pub head_underwater: bool,
}

/// Physically based 3D water volume with directional waves, expanding ripples,
/// Archimedes buoyancy, quadratic hydrodynamic drag, and flow currents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterVolume3D {
    pub center: Vec3,
    pub half_extents: Vec3,
    /// Fluid mass density in kg/m^3 (freshwater ~ 1000.0).
    pub density: f32,
    pub wave_amplitude: f32,
    pub wave_speed: f32,
    pub flow_velocity: Vec3,
    pub linear_drag: f32,
    pub quadratic_drag: f32,
    #[serde(skip)]
    pub ripples: Vec<WaterRipple>,
}

impl Default for WaterVolume3D {
    fn default() -> Self {
        Self {
            center: Vec3::new(0.0, -0.5, 0.0),
            half_extents: Vec3::new(6.0, 0.5, 6.0),
            density: 1000.0,
            wave_amplitude: 0.12,
            wave_speed: 1.6,
            flow_velocity: Vec3::ZERO,
            linear_drag: 2.8,
            quadratic_drag: 0.45,
            ripples: Vec::new(),
        }
    }
}

impl WaterVolume3D {
    pub fn new(center: Vec3, half_extents: Vec3) -> Self {
        Self {
            center,
            half_extents: half_extents.abs(),
            ..Default::default()
        }
    }

    #[inline]
    pub fn base_surface_y(&self) -> f32 {
        self.center.y + self.half_extents.y
    }

    #[inline]
    pub fn bed_y(&self) -> f32 {
        self.center.y - self.half_extents.y
    }

    #[inline]
    pub fn contains_xz(&self, x: f32, z: f32) -> bool {
        (x - self.center.x).abs() <= self.half_extents.x
            && (z - self.center.z).abs() <= self.half_extents.z
    }

    /// Evaluates the combined directional Gerstner-like wave octaves + local ripples at `(x, z, time)`.
    pub fn surface_height(&self, x: f32, z: f32, time: f32) -> f32 {
        let base = self.base_surface_y();
        let amp = self.wave_amplitude;
        let t = time * self.wave_speed;

        let mut h = 0.0;
        if amp.abs() > 1e-6 {
            let w1 = (x * 0.72 + z * 0.44 + t * 1.15).sin();
            let w2 = (x * -0.48 + z * 0.85 - t * 1.45).sin() * 0.55;
            let w3 = (x * 1.35 + z * -1.10 + t * 2.10).cos() * 0.30;
            let w4 = ((x - z) * 2.1 + t * 2.8).sin() * 0.15;
            h += amp * (w1 + w2 + w3 + w4) * 0.52;
        }

        for r in &self.ripples {
            h += r.evaluate(x, z, time);
        }

        base + h
    }

    /// Central finite-difference surface normal pointing upward.
    pub fn surface_normal(&self, x: f32, z: f32, time: f32) -> Vec3 {
        let eps = 0.12;
        let hx1 = self.surface_height(x + eps, z, time);
        let hx0 = self.surface_height(x - eps, z, time);
        let hz1 = self.surface_height(x, z + eps, time);
        let hz0 = self.surface_height(x, z - eps, time);
        Vec3::new(hx0 - hx1, 2.0 * eps, hz0 - hz1).normalized()
    }

    pub fn add_ripple(&mut self, x: f32, z: f32, time: f32, amplitude: f32) {
        self.ripples.retain(|r| time - r.start_time <= 4.5);
        if self.ripples.len() >= 16 {
            self.ripples.remove(0);
        }
        self.ripples.push(WaterRipple {
            origin_xz: Vec2::new(x, z),
            start_time: time,
            amplitude: amplitude.clamp(0.02, 0.45),
            speed: 3.4,
            wavelength: 1.5,
            decay: 0.95,
        });
    }

    /// Evaluates Archimedes buoyancy + linear/quadratic hydrodynamic drag + surface damping.
    pub fn evaluate_buoyancy(
        &self,
        pos: Vec3,
        vel: Vec3,
        body_height: f32,
        body_density: f32,
        gravity: f32,
        time: f32,
    ) -> BuoyancyResult {
        let surface_y = self.surface_height(pos.x, pos.z, time);
        if !self.contains_xz(pos.x, pos.z) {
            return BuoyancyResult {
                surface_y,
                ..Default::default()
            };
        }

        let safe_h = body_height.max(0.1);
        let bottom_y = pos.y - safe_h * 0.5;
        if bottom_y >= surface_y || pos.y + safe_h * 0.5 < self.bed_y() - 1.0 {
            return BuoyancyResult {
                surface_y,
                ..Default::default()
            };
        }

        let h_sub = (surface_y - bottom_y).clamp(0.0, safe_h);
        let f_sub = h_sub / safe_h;

        // Archimedes upward buoyant acceleration: (rho_water / rho_body) * g * f_sub
        let buoy_accel_y = (self.density / body_density.max(1.0)) * gravity * f_sub;

        // Hydrodynamic drag relative to water flow current
        let v_rel = vel - self.flow_velocity;
        let speed = v_rel.length();
        let drag_factor = (self.linear_drag + self.quadratic_drag * speed) * f_sub;
        let mut accel = -v_rel * drag_factor;
        accel.y += buoy_accel_y - vel.y * 1.6 * f_sub;

        // Gentle horizontal wave-slope push for floating bodies near surface
        if f_sub < 0.98 {
            let n = self.surface_normal(pos.x, pos.z, time);
            accel.x += n.x * 2.5 * f_sub;
            accel.z += n.z * 2.5 * f_sub;
        }

        let head_underwater = (pos.y + safe_h * 0.32) < surface_y;
        BuoyancyResult {
            submerged_fraction: f_sub,
            surface_y,
            acceleration: accel,
            is_submerged: f_sub > 0.0,
            head_underwater,
        }
    }

    #[inline]
    pub fn check_splash(was_submerged: bool, now_submerged: bool, vertical_vel: f32) -> Option<f32> {
        if !was_submerged && now_submerged && vertical_vel < -1.5 {
            Some((vertical_vel.abs() / 10.0).clamp(0.25, 1.5))
        } else {
            None
        }
    }
}
