use super::{Canvas, Color, Mesh3D, Texture};
use crate::math::{Mat4, Vec2, Vec3, Vec4};
use crate::physics::Ray3D;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShadingMode {
    Flat,
    Gouraud,
}

#[derive(Debug, Clone)]
pub struct Material3D {
    pub albedo: Color,
    pub texture: Option<Rc<Texture>>,
    pub uv_scale: Vec2,
    pub ambient: f32,
    pub diffuse: f32,
    pub specular: f32,
    pub shininess: f32,
    pub emissive: Color,
    pub opacity: f32,
    pub fresnel: f32,
    pub bilinear: bool,
    pub unlit: bool,
    pub wireframe: bool,
    pub double_sided: bool,
    pub shading: ShadingMode,
}

impl Default for Material3D {
    fn default() -> Self {
        Self {
            albedo: Color::WHITE,
            texture: None,
            uv_scale: Vec2::ONE,
            ambient: 0.28,
            diffuse: 0.85,
            specular: 0.25,
            shininess: 24.0,
            emissive: Color::BLACK,
            opacity: 1.0,
            fresnel: 0.0,
            bilinear: false,
            unlit: false,
            wireframe: false,
            double_sided: false,
            shading: ShadingMode::Gouraud,
        }
    }
}

impl Material3D {
    pub fn solid(albedo: Color) -> Self {
        Self {
            albedo,
            ..Default::default()
        }
    }

    pub fn textured(texture: Rc<Texture>) -> Self {
        Self {
            texture: Some(texture),
            ..Default::default()
        }
    }

    pub fn emissive(color: Color) -> Self {
        Self {
            albedo: color,
            emissive: Color::BLACK,
            unlit: true,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionalLight {
    /// Direction *from* surface *toward* the light source, or travel direction?
    /// Stored as light propagation direction (e.g. `Vec3::new(-0.4, -1.0, -0.3)` points downward).
    pub direction: Vec3,
    pub color: Color,
    pub intensity: f32,
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: Vec3::new(-0.45, -1.0, -0.35).normalized(),
            color: Color::rgb(255, 246, 228),
            intensity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLight {
    pub position: Vec3,
    pub color: Color,
    pub intensity: f32,
    pub range: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogSettings {
    pub enabled: bool,
    pub color: Color,
    pub start: f32,
    pub end: f32,
}

impl Default for FogSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            color: Color::rgb(26, 32, 46),
            start: 18.0,
            end: 65.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkySettings {
    pub top_color: Color,
    pub horizon_color: Color,
    pub bottom_color: Color,
    pub sun_dir: Option<Vec3>,
    pub sun_color: Color,
}

impl Default for SkySettings {
    fn default() -> Self {
        Self {
            top_color: Color::rgb(24, 48, 92),
            horizon_color: Color::rgb(96, 136, 178),
            bottom_color: Color::rgb(32, 34, 42),
            sun_dir: Some(Vec3::new(0.45, 0.75, 0.35).normalized()),
            sun_color: Color::rgb(255, 236, 180),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraState3D {
    pub position: Vec3,
    pub view: Mat4,
    pub projection: Mat4,
    pub view_proj: Mat4,
    pub near: f32,
    pub far: f32,
    pub fov_y_rad: f32,
}

impl CameraState3D {
    pub fn from_look_at(
        position: Vec3,
        target: Vec3,
        up: Vec3,
        fov_y_rad: f32,
        aspect: f32,
        near: f32,
        far: f32,
    ) -> Self {
        let view = Mat4::look_at_rh(position, target, up);
        let projection = Mat4::perspective_rh(fov_y_rad, aspect, near, far);
        let view_proj = projection * view;
        Self {
            position,
            view,
            projection,
            view_proj,
            near,
            far,
            fov_y_rad,
        }
    }

    pub fn from_matrix(
        world_matrix: &Mat4,
        fov_y_rad: f32,
        aspect: f32,
        near: f32,
        far: f32,
    ) -> Self {
        let position = world_matrix.translation();
        let forward = world_matrix.transform_vector(Vec3::FORWARD).normalized();
        let up = world_matrix.transform_vector(Vec3::UP).normalized();
        let target = position + if forward.length_squared() > 1e-6 { forward } else { Vec3::FORWARD };
        let safe_up = if up.length_squared() > 1e-6 { up } else { Vec3::UP };
        Self::from_look_at(position, target, safe_up, fov_y_rad, aspect, near, far)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RasterScratch {
    pub world_pos: Vec<Vec3>,
    pub world_norm: Vec<Vec3>,
    pub vert_light: Vec<[f32; 3]>,
    pub vert_fresnel: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct Render3DState {
    pub camera: CameraState3D,
    pub camera_override: Option<CameraState3D>,
    pub ambient_color: Color,
    pub directional_lights: Vec<DirectionalLight>,
    pub point_lights: Vec<PointLight>,
    pub fog: FogSettings,
    pub wireframe_override: bool,
    pub triangles_drawn: usize,
    pub(crate) scratch: RasterScratch,
}

impl Default for Render3DState {
    fn default() -> Self {
        Self {
            camera: CameraState3D::from_look_at(
                Vec3::new(0.0, 3.0, 8.0),
                Vec3::ZERO,
                Vec3::UP,
                60.0f32.to_radians(),
                16.0 / 9.0,
                0.1,
                160.0,
            ),
            camera_override: None,
            ambient_color: Color::rgb(52, 60, 78),
            directional_lights: vec![DirectionalLight::default()],
            point_lights: Vec::new(),
            fog: FogSettings::default(),
            wireframe_override: false,
            triangles_drawn: 0,
            scratch: RasterScratch::default(),
        }
    }
}

impl Render3DState {
    #[inline]
    pub fn active_camera(&self) -> &CameraState3D {
        self.camera_override.as_ref().unwrap_or(&self.camera)
    }
}

#[derive(Clone, Copy)]
struct ClipVertex {
    clip: Vec4,
    uv: Vec2,
    light: [f32; 3],
    cam_dist: f32,
    fresnel: f32,
}

impl ClipVertex {
    #[inline]
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        Self {
            clip: Vec4::new(
                a.clip.x + (b.clip.x - a.clip.x) * t,
                a.clip.y + (b.clip.y - a.clip.y) * t,
                a.clip.z + (b.clip.z - a.clip.z) * t,
                a.clip.w + (b.clip.w - a.clip.w) * t,
            ),
            uv: a.uv.lerp(b.uv, t),
            light: [
                a.light[0] + (b.light[0] - a.light[0]) * t,
                a.light[1] + (b.light[1] - a.light[1]) * t,
                a.light[2] + (b.light[2] - a.light[2]) * t,
            ],
            cam_dist: a.cam_dist + (b.cam_dist - a.cam_dist) * t,
            fresnel: a.fresnel + (b.fresnel - a.fresnel) * t,
        }
    }
}

#[derive(Clone, Copy)]
struct ScreenVertex {
    sx: f32,
    sy: f32,
    ndc_z: f32,
    inv_w: f32,
    u_over_w: f32,
    v_over_w: f32,
    light_over_w: [f32; 3],
    dist_over_w: f32,
    fresnel_over_w: f32,
}

impl Canvas {
    pub fn clear_depth(&mut self) {
        self.depth_buffer.fill(f32::INFINITY);
        self.render_3d.triangles_drawn = 0;
    }

    pub fn set_camera_3d(&mut self, cam: CameraState3D) {
        if self.render_3d.camera_override.is_none() {
            self.render_3d.camera = cam;
        }
    }

    pub fn set_camera_3d_override(&mut self, cam: CameraState3D) {
        self.render_3d.camera_override = Some(cam);
    }

    pub fn clear_camera_3d_override(&mut self) {
        self.render_3d.camera_override = None;
    }

    /// Renders a perspective sky gradient + optional sun disc and resets depth buffer.
    pub fn draw_sky_3d(&mut self, sky: &SkySettings) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let cam = *self.render_3d.active_camera();
        let inv_vp = cam.view_proj.inverse();
        let h_f = self.height as f32;
        let w = self.width;

        for y in 0..self.height {
            let v_ndc = 1.0 - (2.0 * (y as f32 + 0.5)) / h_f;
            let ray_y = if let Some(ref inv) = inv_vp {
                let far_pt = inv.transform_point(Vec3::new(0.0, v_ndc, 0.9));
                (far_pt - cam.position).normalized().y
            } else {
                v_ndc * 0.5
            };

            let col = if ray_y >= 0.0 {
                let t = ray_y.clamp(0.0, 1.0).powf(0.65);
                lerp_color(sky.horizon_color, sky.top_color, t)
            } else {
                let t = (-ray_y).clamp(0.0, 1.0).powf(0.7);
                lerp_color(sky.horizon_color, sky.bottom_color, t)
            };

            let val = col.to_u32();
            let row_start = y * w;
            self.buffer[row_start..row_start + w].fill(val);
        }

        if let Some(sun_dir) = sky.sun_dir {
            let far_sun = cam.position + sun_dir.normalized() * (cam.far * 0.8);
            if let Some((sun_px, _)) = self.project_3d_to_screen(far_sun) {
                let halo_r = (self.height as f32 * 0.09).max(10.0);
                let disc_r = (self.height as f32 * 0.032).max(4.0);
                self.draw_circle(
                    sun_px,
                    halo_r,
                    Color::rgba(sky.sun_color.r, sky.sun_color.g, sky.sun_color.b, 55),
                    true,
                );
                self.draw_circle(sun_px, disc_r, sky.sun_color, true);
            }
        }

        self.depth_buffer.fill(f32::INFINITY);
        self.render_3d.triangles_drawn = 0;
    }

    /// Projects a world-space point into `(screen_xy, ndc_z)` if in front of the near plane.
    pub fn project_3d_to_screen(&self, world_pos: Vec3) -> Option<(Vec2, f32)> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let cam = self.render_3d.active_camera();
        let clip = cam.view_proj.mul_vec4(Vec4::from_vec3(world_pos, 1.0));
        if clip.z < 0.0 || clip.w <= 1e-4 {
            return None;
        }
        let inv_w = 1.0 / clip.w;
        let ndc_x = clip.x * inv_w;
        let ndc_y = clip.y * inv_w;
        let ndc_z = clip.z * inv_w;
        let sx = (ndc_x + 1.0) * 0.5 * self.width as f32;
        let sy = (1.0 - ndc_y) * 0.5 * self.height as f32;
        Some((Vec2::new(sx, sy), ndc_z))
    }

    /// Unprojects a screen pixel position into a world-space `Ray3D` using the active 3D camera.
    pub fn screen_to_ray_3d(&self, screen_pos: Vec2) -> Option<Ray3D> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let cam = self.render_3d.active_camera();
        let inv_vp = cam.view_proj.inverse()?;
        let ndc_x = (2.0 * screen_pos.x) / self.width as f32 - 1.0;
        let ndc_y = 1.0 - (2.0 * screen_pos.y) / self.height as f32;

        let near_pt = inv_vp.transform_point(Vec3::new(ndc_x, ndc_y, 0.0));
        let far_pt = inv_vp.transform_point(Vec3::new(ndc_x, ndc_y, 1.0));
        let dir = (far_pt - near_pt).normalized();
        if dir.length_squared() < 1e-8 {
            return None;
        }
        Some(Ray3D::new(near_pt, dir))
    }

    /// Draws a 3D line segment clipped against the near plane, optionally depth-tested.
    pub fn draw_line_3d(&mut self, a: Vec3, b: Vec3, color: Color, depth_test: bool) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let cam = *self.render_3d.active_camera();
        let ca = cam.view_proj.mul_vec4(Vec4::from_vec3(a, 1.0));
        let cb = cam.view_proj.mul_vec4(Vec4::from_vec3(b, 1.0));

        let mut p0 = ca;
        let mut p1 = cb;
        if p0.z < 0.0 && p1.z < 0.0 {
            return;
        }
        if p0.z < 0.0 {
            let t = -p0.z / (p1.z - p0.z);
            p0 = lerp_vec4(p0, p1, t);
        } else if p1.z < 0.0 {
            let t = -p1.z / (p0.z - p1.z);
            p1 = lerp_vec4(p1, p0, t);
        }

        if p0.w <= 1e-4 || p1.w <= 1e-4 {
            return;
        }

        let w_f = self.width as f32;
        let h_f = self.height as f32;
        let s0 = Vec3::new(
            ((p0.x / p0.w) + 1.0) * 0.5 * w_f,
            (1.0 - (p0.y / p0.w)) * 0.5 * h_f,
            p0.z / p0.w,
        );
        let s1 = Vec3::new(
            ((p1.x / p1.w) + 1.0) * 0.5 * w_f,
            (1.0 - (p1.y / p1.w)) * 0.5 * h_f,
            p1.z / p1.w,
        );

        let dx = s1.x - s0.x;
        let dy = s1.y - s0.y;
        let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 2048.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px = (s0.x + dx * t).round() as i32;
            let py = (s0.y + dy * t).round() as i32;
            if px < 0 || px >= self.width as i32 || py < 0 || py >= self.height as i32 {
                continue;
            }
            let z = s0.z + (s1.z - s0.z) * t;
            if z < 0.0 || z > 1.0 {
                continue;
            }
            let idx = py as usize * self.width + px as usize;
            if !depth_test || z <= self.depth_buffer[idx] + 1e-4 {
                if depth_test {
                    self.depth_buffer[idx] = z;
                }
                self.set_pixel(px, py, color);
            }
        }
    }

    /// Draws an editor/reference XZ grid and optional RGB world origin axes.
    pub fn draw_grid_3d(&mut self, half_extent: i32, step: f32, grid_color: Color, show_axes: bool) {
        let max_coord = half_extent as f32 * step;
        for i in -half_extent..=half_extent {
            if show_axes && i == 0 {
                continue;
            }
            let p = i as f32 * step;
            self.draw_line_3d(
                Vec3::new(p, 0.0, -max_coord),
                Vec3::new(p, 0.0, max_coord),
                grid_color,
                true,
            );
            self.draw_line_3d(
                Vec3::new(-max_coord, 0.0, p),
                Vec3::new(max_coord, 0.0, p),
                grid_color,
                true,
            );
        }

        if show_axes {
            self.draw_line_3d(
                Vec3::new(-max_coord, 0.0, 0.0),
                Vec3::new(max_coord, 0.0, 0.0),
                Color::rgb(210, 60, 60),
                true,
            );
            self.draw_line_3d(
                Vec3::new(0.0, 0.0, -max_coord),
                Vec3::new(0.0, 0.0, max_coord),
                Color::rgb(65, 130, 230),
                true,
            );
            self.draw_line_3d(
                Vec3::ZERO,
                Vec3::new(0.0, 2.5, 0.0),
                Color::rgb(70, 215, 95),
                true,
            );
        }
    }

    /// Draws a camera-facing depth-tested 3D billboard sprite or soft particle orb.
    pub fn draw_billboard_3d(
        &mut self,
        world_pos: Vec3,
        size: Vec2,
        color: Color,
        texture: Option<&Texture>,
    ) {
        if self.width == 0 || self.height == 0 || color.a == 0 {
            return;
        }
        let cam = self.render_3d.active_camera();
        let view_pos = cam.view.transform_point(world_pos);
        let view_depth = -view_pos.z;
        if view_depth <= cam.near || view_depth >= cam.far {
            return;
        }
        let Some((center, ndc_z)) = self.project_3d_to_screen(world_pos) else {
            return;
        };
        if ndc_z < 0.0 || ndc_z > 1.0 {
            return;
        }

        let max_bb = (self.height as f32 * 0.24).max(64.0);
        let raw_px_h = (size.y / (2.0 * view_depth * (cam.fov_y_rad * 0.5).tan())) * self.height as f32;
        let px_h = raw_px_h.min(max_bb);
        let px_w = (raw_px_h * (size.x / size.y.max(1e-4))).min(max_bb);
        if px_w < 0.5 || px_h < 0.5 {
            return;
        }
        // Fade oversized near-camera particles so they don't blind the view or tank CPU fillrate
        let near_fade = ((view_depth - 0.35) / 0.55).clamp(0.15, 1.0);
        let eff_alpha_scale = near_fade * (px_h / raw_px_h.max(1.0)).clamp(0.2, 1.0);
        let eff_alpha_base = (color.a as f32 * eff_alpha_scale) as u8;
        if eff_alpha_base < 3 {
            return;
        }

        let half_w = px_w * 0.5;
        let half_h = px_h * 0.5;
        let x0 = ((center.x - half_w).floor() as i32).max(0);
        let x1 = ((center.x + half_w).ceil() as i32).min(self.width as i32 - 1);
        let y0 = ((center.y - half_h).floor() as i32).max(0);
        let y1 = ((center.y + half_h).ceil() as i32).min(self.height as i32 - 1);

        let w_us = self.width;
        let inv_pw = 1.0 / px_w.max(1e-4);
        let inv_ph = 1.0 / px_h.max(1e-4);
        let left_x = center.x - half_w;
        let top_y = center.y - half_h;

        for py in y0..=y1 {
            let v = ((py as f32 + 0.5) - top_y) * inv_ph;
            let dy = (v - 0.5) * 2.0;
            let dy2 = dy * dy;
            let row_off = py as usize * w_us;
            for px in x0..=x1 {
                let idx = row_off + px as usize;
                if ndc_z >= self.depth_buffer[idx] {
                    continue;
                }
                let u = ((px as f32 + 0.5) - left_x) * inv_pw;
                let (pr, pg, pb, pa) = if let Some(tex) = texture {
                    let s = tex.sample_wrapped(u, v);
                    if s.a == 0 {
                        continue;
                    }
                    (
                        ((s.r as u16 * color.r as u16) / 255) as u8,
                        ((s.g as u16 * color.g as u16) / 255) as u8,
                        ((s.b as u16 * color.b as u16) / 255) as u8,
                        ((s.a as u16 * eff_alpha_base as u16) / 255) as u8,
                    )
                } else {
                    let dx = (u - 0.5) * 2.0;
                    let r2 = dx * dx + dy2;
                    if r2 > 1.0 {
                        continue;
                    }
                    let falloff = (1.0 - r2).sqrt();
                    (
                        color.r,
                        color.g,
                        color.b,
                        (eff_alpha_base as f32 * falloff) as u8,
                    )
                };

                if pa >= 250 {
                    self.buffer[idx] = ((pr as u32) << 16) | ((pg as u32) << 8) | (pb as u32);
                    self.depth_buffer[idx] = ndc_z;
                } else if pa > 2 {
                    let a = pa as u32;
                    let inv_a = 255 - a;
                    let bg = self.buffer[idx];
                    let bg_r = (bg >> 16) & 0xFF;
                    let bg_g = (bg >> 8) & 0xFF;
                    let bg_b = bg & 0xFF;
                    let out_r = (pr as u32 * a + bg_r * inv_a) / 255;
                    let out_g = (pg as u32 * a + bg_g * inv_a) / 255;
                    let out_b = (pb as u32 * a + bg_b * inv_a) / 255;
                    self.buffer[idx] = (out_r << 16) | (out_g << 8) | out_b;
                }
            }
        }
    }

    /// Draws a soft dark grounded blob shadow on an XZ surface slightly above `world_pos.y`.
    pub fn draw_shadow_blob_3d(&mut self, world_pos: Vec3, radius: f32, opacity: f32) {
        if self.width == 0 || self.height == 0 || radius <= 0.0 || opacity <= 0.0 {
            return;
        }
        let cam = self.render_3d.active_camera();
        let shadow_center = Vec3::new(world_pos.x, world_pos.y + 0.025, world_pos.z);
        let view_pos = cam.view.transform_point(shadow_center);
        let view_depth = -view_pos.z;
        if view_depth <= cam.near || view_depth >= cam.far {
            return;
        }

        let Some((center_px, ndc_z)) = self.project_3d_to_screen(shadow_center) else {
            return;
        };
        let Some((edge_px, _)) =
            self.project_3d_to_screen(shadow_center + Vec3::new(radius, 0.0, 0.0))
        else {
            return;
        };

        let rx = (edge_px.x - center_px.x)
            .hypot(edge_px.y - center_px.y)
            .clamp(2.0, 96.0);
        let ry = (rx * 0.55).max(1.5);

        let x0 = ((center_px.x - rx).floor() as i32).max(0);
        let x1 = ((center_px.x + rx).ceil() as i32).min(self.width as i32 - 1);
        let y0 = ((center_px.y - ry).floor() as i32).max(0);
        let y1 = ((center_px.y + ry).ceil() as i32).min(self.height as i32 - 1);
        let alpha_max = opacity.clamp(0.0, 0.9) * 255.0;

        for py in y0..=y1 {
            let ny = (py as f32 + 0.5 - center_px.y) / ry;
            for px in x0..=x1 {
                let nx = (px as f32 + 0.5 - center_px.x) / rx;
                let d2 = nx * nx + ny * ny;
                if d2 > 1.0 {
                    continue;
                }
                let idx = py as usize * self.width + px as usize;
                if ndc_z <= self.depth_buffer[idx] + 0.002 {
                    let a = (alpha_max * (1.0 - d2)) as u8;
                    if a > 2 {
                        self.set_pixel(px, py, Color::rgba(8, 10, 14, a));
                    }
                }
            }
        }
    }

    /// Draws a 3D skeleton bone segment with a compact joint marker for live rig inspection.
    pub fn draw_bone_segment_3d(&mut self, start: Vec3, end: Vec3, color: Color) {
        self.draw_line_3d(start, end, color, false);
        let r = 0.045;
        let marker_col = Color::rgb(255, 228, 96);
        self.draw_line_3d(start - Vec3::RIGHT * r, start + Vec3::RIGHT * r, marker_col, false);
        self.draw_line_3d(start - Vec3::UP * r, start + Vec3::UP * r, marker_col, false);
        self.draw_line_3d(start - Vec3::BACK * r, start + Vec3::BACK * r, marker_col, false);
    }

    /// Rasterizes a 3D triangle mesh with perspective-correct depth, lighting, texturing, and fog.
    pub fn draw_mesh_3d(&mut self, mesh: &Mesh3D, model: &Mat4, material: &Material3D) {
        if self.width == 0 || self.height == 0 || mesh.indices.is_empty() {
            return;
        }

        let cam = *self.render_3d.active_camera();
        let mvp = cam.view_proj * *model;
        let ambient_rgb = [
            self.render_3d.ambient_color.r as f32 / 255.0,
            self.render_3d.ambient_color.g as f32 / 255.0,
            self.render_3d.ambient_color.b as f32 / 255.0,
        ];

        let mut world_pos = std::mem::take(&mut self.render_3d.scratch.world_pos);
        let mut world_norm = std::mem::take(&mut self.render_3d.scratch.world_norm);
        let mut vert_light = std::mem::take(&mut self.render_3d.scratch.vert_light);
        let mut vert_fresnel = std::mem::take(&mut self.render_3d.scratch.vert_fresnel);

        world_pos.clear();
        world_norm.clear();
        vert_light.clear();
        vert_fresnel.clear();

        let vlen = mesh.vertices.len();
        world_pos.reserve(vlen);
        world_norm.reserve(vlen);
        vert_light.reserve(vlen);
        vert_fresnel.reserve(vlen);

        let is_gouraud = material.shading == ShadingMode::Gouraud;
        let has_fresnel = material.fresnel > 0.0;
        let need_norms = (!material.unlit) || has_fresnel;

        // Pre-normalize directional light directions once per mesh draw call
        let mut norm_dir_lights = [DirectionalLight::default(); 4];
        let dir_count = self.render_3d.directional_lights.len().min(4);
        for (di, dl) in self.render_3d.directional_lights.iter().take(dir_count).enumerate() {
            let mut copy = *dl;
            copy.direction = (-dl.direction).normalized();
            norm_dir_lights[di] = copy;
        }
        let dir_slice = &norm_dir_lights[..dir_count];

        for v in &mesh.vertices {
            let wp = model.transform_point(v.position);
            let wn = if need_norms {
                model.transform_normal(v.normal)
            } else {
                Vec3::UP
            };
            world_pos.push(wp);
            world_norm.push(wn);

            let fresnel = if has_fresnel {
                let view_dir = (cam.position - wp).normalized();
                let ndotv = wn.dot(view_dir).abs().clamp(0.0, 1.0);
                material.fresnel * (1.0 - ndotv).powi(3)
            } else {
                0.0
            };
            vert_fresnel.push(fresnel);

            if is_gouraud {
                let l = evaluate_lighting(
                    wp,
                    wn,
                    v.color,
                    cam.position,
                    material,
                    ambient_rgb,
                    dir_slice,
                    &self.render_3d.point_lights,
                );
                vert_light.push(l);
            } else {
                vert_light.push([1.0, 1.0, 1.0]);
            }
        }

        let w_f = self.width as f32;
        let h_f = self.height as f32;
        let fog = self.render_3d.fog;
        let fog_span = (fog.end - fog.start).max(0.01);
        let inv_fog_span = 1.0 / fog_span;
        let is_wireframe = material.wireframe || self.render_3d.wireframe_override;
        let is_translucent = material.opacity < 0.999;
        let fast_opaque_solid = material.texture.is_none() && !is_translucent && !has_fresnel;
        let fast_opaque_textured =
            material.texture.is_some() && !material.bilinear && !is_translucent && !has_fresnel;

        let alb_r = material.albedo.r as f32;
        let alb_g = material.albedo.g as f32;
        let alb_b = material.albedo.b as f32;
        let em_r = material.emissive.r as f32;
        let em_g = material.emissive.g as f32;
        let em_b = material.emissive.b as f32;

        for &[i0, i1, i2] in &mesh.indices {
            if i0 >= vlen || i1 >= vlen || i2 >= vlen {
                continue;
            }

            let v0 = &mesh.vertices[i0];
            let v1 = &mesh.vertices[i1];
            let v2 = &mesh.vertices[i2];

            let c0 = mvp.mul_vec4(Vec4::from_vec3(v0.position, 1.0));
            let c1 = mvp.mul_vec4(Vec4::from_vec3(v1.position, 1.0));
            let c2 = mvp.mul_vec4(Vec4::from_vec3(v2.position, 1.0));

            if (clip_outcode(c0) & clip_outcode(c1) & clip_outcode(c2)) != 0 {
                continue;
            }

            let (l0, l1, l2) = if material.shading == ShadingMode::Flat {
                let wp0 = world_pos[i0];
                let wp1 = world_pos[i1];
                let wp2 = world_pos[i2];
                let face_center = (wp0 + wp1 + wp2) * (1.0 / 3.0);
                let face_normal = (wp1 - wp0).cross(wp2 - wp0).normalized();
                let fl = evaluate_lighting(
                    face_center,
                    face_normal,
                    v0.color,
                    cam.position,
                    material,
                    ambient_rgb,
                    dir_slice,
                    &self.render_3d.point_lights,
                );
                (fl, fl, fl)
            } else {
                (vert_light[i0], vert_light[i1], vert_light[i2])
            };

            let cv0 = ClipVertex {
                clip: c0,
                uv: Vec2::new(v0.uv.x * material.uv_scale.x, v0.uv.y * material.uv_scale.y),
                light: l0,
                cam_dist: world_pos[i0].distance_to(cam.position),
                fresnel: vert_fresnel[i0],
            };
            let cv1 = ClipVertex {
                clip: c1,
                uv: Vec2::new(v1.uv.x * material.uv_scale.x, v1.uv.y * material.uv_scale.y),
                light: l1,
                cam_dist: world_pos[i1].distance_to(cam.position),
                fresnel: vert_fresnel[i1],
            };
            let cv2 = ClipVertex {
                clip: c2,
                uv: Vec2::new(v2.uv.x * material.uv_scale.x, v2.uv.y * material.uv_scale.y),
                light: l2,
                cam_dist: world_pos[i2].distance_to(cam.position),
                fresnel: vert_fresnel[i2],
            };

            let clipped = clip_triangle_near(cv0, cv1, cv2);
            for tri in clipped {
                let Some([s0, mut s1, mut s2]) = project_clip_tri(tri, w_f, h_f) else {
                    continue;
                };

                let mut area = edge_fn(s0.sx, s0.sy, s1.sx, s1.sy, s2.sx, s2.sy);
                if area.abs() < 1e-3 {
                    continue;
                }
                if area > 0.0 {
                    if !material.double_sided {
                        continue;
                    }
                    std::mem::swap(&mut s1, &mut s2);
                    area = -area;
                }

                self.render_3d.triangles_drawn += 1;

                if is_wireframe {
                    let wire_col = Color::rgb(
                        (alb_r * s0.light_over_w[0] / s0.inv_w).clamp(0.0, 255.0) as u8,
                        (alb_g * s0.light_over_w[1] / s0.inv_w).clamp(0.0, 255.0) as u8,
                        (alb_b * s0.light_over_w[2] / s0.inv_w).clamp(0.0, 255.0) as u8,
                    );
                    self.draw_screen_line_depth(s0.sx, s0.sy, s0.ndc_z, s1.sx, s1.sy, s1.ndc_z, wire_col);
                    self.draw_screen_line_depth(s1.sx, s1.sy, s1.ndc_z, s2.sx, s2.sy, s2.ndc_z, wire_col);
                    self.draw_screen_line_depth(s2.sx, s2.sy, s2.ndc_z, s0.sx, s0.sy, s0.ndc_z, wire_col);
                    continue;
                }

                let min_x = (s0.sx.min(s1.sx).min(s2.sx).floor() as i32).max(0);
                let max_x = (s0.sx.max(s1.sx).max(s2.sx).ceil() as i32).min(self.width as i32 - 1);
                let min_y = (s0.sy.min(s1.sy).min(s2.sy).floor() as i32).max(0);
                let max_y = (s0.sy.max(s1.sy).max(s2.sy).ceil() as i32).min(self.height as i32 - 1);

                if min_x > max_x || min_y > max_y {
                    continue;
                }

                let inv_area = 1.0 / area;
                let fx0 = min_x as f32 + 0.5;
                let fy0 = min_y as f32 + 0.5;
                let mut b0_row = edge_fn(s1.sx, s1.sy, s2.sx, s2.sy, fx0, fy0) * inv_area;
                let mut b1_row = edge_fn(s2.sx, s2.sy, s0.sx, s0.sy, fx0, fy0) * inv_area;
                let mut b2_row = edge_fn(s0.sx, s0.sy, s1.sx, s1.sy, fx0, fy0) * inv_area;
                let db0_dx = (s1.sy - s2.sy) * inv_area;
                let db0_dy = (s2.sx - s1.sx) * inv_area;
                let db1_dx = (s2.sy - s0.sy) * inv_area;
                let db1_dy = (s0.sx - s2.sx) * inv_area;
                let db2_dx = (s0.sy - s1.sy) * inv_area;
                let db2_dy = (s1.sx - s0.sx) * inv_area;

                let dz_dx = db0_dx * s0.ndc_z + db1_dx * s1.ndc_z + db2_dx * s2.ndc_z;
                let dinvw_dx = db0_dx * s0.inv_w + db1_dx * s1.inv_w + db2_dx * s2.inv_w;
                let dlr_dx =
                    db0_dx * s0.light_over_w[0] + db1_dx * s1.light_over_w[0] + db2_dx * s2.light_over_w[0];
                let dlg_dx =
                    db0_dx * s0.light_over_w[1] + db1_dx * s1.light_over_w[1] + db2_dx * s2.light_over_w[1];
                let dlb_dx =
                    db0_dx * s0.light_over_w[2] + db1_dx * s1.light_over_w[2] + db2_dx * s2.light_over_w[2];
                let ddist_dx = db0_dx * s0.dist_over_w + db1_dx * s1.dist_over_w + db2_dx * s2.dist_over_w;

                if fast_opaque_solid {
                    for py in min_y..=max_y {
                        let row_offset = py as usize * self.width;
                        let mut b0 = b0_row;
                        let mut b1 = b1_row;
                        let mut b2 = b2_row;
                        let mut px = min_x;
                        while px <= max_x && !(b0 >= 0.0 && b1 >= 0.0 && b2 >= 0.0) {
                            b0 += db0_dx;
                            b1 += db1_dx;
                            b2 += db2_dx;
                            px += 1;
                        }
                        if px <= max_x {
                            let mut z = b0 * s0.ndc_z + b1 * s1.ndc_z + b2 * s2.ndc_z;
                            let mut inv_w = b0 * s0.inv_w + b1 * s1.inv_w + b2 * s2.inv_w;
                            let mut lr_ow =
                                b0 * s0.light_over_w[0] + b1 * s1.light_over_w[0] + b2 * s2.light_over_w[0];
                            let mut lg_ow =
                                b0 * s0.light_over_w[1] + b1 * s1.light_over_w[1] + b2 * s2.light_over_w[1];
                            let mut lb_ow =
                                b0 * s0.light_over_w[2] + b1 * s1.light_over_w[2] + b2 * s2.light_over_w[2];
                            let mut dist_ow = b0 * s0.dist_over_w + b1 * s1.dist_over_w + b2 * s2.dist_over_w;

                            while px + 7 <= max_x
                                && (b0 + db0_dx * 7.0) >= 0.0
                                && (b1 + db1_dx * 7.0) >= 0.0
                                && (b2 + db2_dx * 7.0) >= 0.0
                            {
                                let inv_w_end = inv_w + dinvw_dx * 8.0;
                                if inv_w <= 1e-7 || inv_w_end <= 1e-7 {
                                    break;
                                }
                                let w0s = 1.0 / inv_w;
                                let w1s = 1.0 / inv_w_end;
                                let (mut r0, mut g0, mut b0c) = (
                                    alb_r * (lr_ow * w0s) + em_r,
                                    alb_g * (lg_ow * w0s) + em_g,
                                    alb_b * (lb_ow * w0s) + em_b,
                                );
                                let lr_ow1 = lr_ow + dlr_dx * 8.0;
                                let lg_ow1 = lg_ow + dlg_dx * 8.0;
                                let lb_ow1 = lb_ow + dlb_dx * 8.0;
                                let dist_ow1 = dist_ow + ddist_dx * 8.0;
                                let (mut r1, mut g1, mut b1c) = (
                                    alb_r * (lr_ow1 * w1s) + em_r,
                                    alb_g * (lg_ow1 * w1s) + em_g,
                                    alb_b * (lb_ow1 * w1s) + em_b,
                                );
                                if fog.enabled {
                                    let f0 = ((dist_ow * w0s - fog.start) * inv_fog_span).clamp(0.0, 1.0);
                                    r0 += (fog.color.r as f32 - r0) * f0;
                                    g0 += (fog.color.g as f32 - g0) * f0;
                                    b0c += (fog.color.b as f32 - b0c) * f0;
                                    let f1 = ((dist_ow1 * w1s - fog.start) * inv_fog_span).clamp(0.0, 1.0);
                                    r1 += (fog.color.r as f32 - r1) * f1;
                                    g1 += (fog.color.g as f32 - g1) * f1;
                                    b1c += (fog.color.b as f32 - b1c) * f1;
                                }
                                let dr = (r1 - r0) * 0.125;
                                let dg = (g1 - g0) * 0.125;
                                let db = (b1c - b0c) * 0.125;
                                let mut rc = r0;
                                let mut gc = g0;
                                let mut bc = b0c;
                                for k in 0..8 {
                                    if z >= 0.0 && z <= 1.0 {
                                        let idx = row_offset + (px + k) as usize;
                                        if z < self.depth_buffer[idx] {
                                            self.depth_buffer[idx] = z;
                                            let fr = rc.clamp(0.0, 255.0) as u32;
                                            let fg = gc.clamp(0.0, 255.0) as u32;
                                            let fb = bc.clamp(0.0, 255.0) as u32;
                                            self.buffer[idx] = (fr << 16) | (fg << 8) | fb;
                                        }
                                    }
                                    z += dz_dx;
                                    rc += dr;
                                    gc += dg;
                                    bc += db;
                                }
                                px += 8;
                                b0 += db0_dx * 8.0;
                                b1 += db1_dx * 8.0;
                                b2 += db2_dx * 8.0;
                                inv_w = inv_w_end;
                                lr_ow = lr_ow1;
                                lg_ow = lg_ow1;
                                lb_ow = lb_ow1;
                                dist_ow = dist_ow1;
                            }

                            while px <= max_x && b0 >= 0.0 && b1 >= 0.0 && b2 >= 0.0 {
                                if z >= 0.0 && z <= 1.0 {
                                    let idx = row_offset + px as usize;
                                    if z < self.depth_buffer[idx] && inv_w > 1e-7 {
                                        let w = 1.0 / inv_w;
                                        let mut r = alb_r * (lr_ow * w) + em_r;
                                        let mut g = alb_g * (lg_ow * w) + em_g;
                                        let mut b = alb_b * (lb_ow * w) + em_b;
                                        if fog.enabled {
                                            let f_t = ((dist_ow * w - fog.start) * inv_fog_span).clamp(0.0, 1.0);
                                            r += (fog.color.r as f32 - r) * f_t;
                                            g += (fog.color.g as f32 - g) * f_t;
                                            b += (fog.color.b as f32 - b) * f_t;
                                        }
                                        self.depth_buffer[idx] = z;
                                        self.buffer[idx] = ((r.clamp(0.0, 255.0) as u32) << 16)
                                            | ((g.clamp(0.0, 255.0) as u32) << 8)
                                            | (b.clamp(0.0, 255.0) as u32);
                                    }
                                }
                                px += 1;
                                b0 += db0_dx;
                                b1 += db1_dx;
                                b2 += db2_dx;
                                z += dz_dx;
                                inv_w += dinvw_dx;
                                lr_ow += dlr_dx;
                                lg_ow += dlg_dx;
                                lb_ow += dlb_dx;
                                dist_ow += ddist_dx;
                            }
                        }
                        b0_row += db0_dy;
                        b1_row += db1_dy;
                        b2_row += db2_dy;
                    }
                } else if fast_opaque_textured {
                    let tex = material.texture.as_ref().unwrap();
                    let tw = tex.width;
                    let th = tex.height;
                    if tw == 0 || th == 0 {
                        continue;
                    }
                    let tw_f = tw as f32;
                    let th_f = th as f32;
                    let pow2_tex = tw.is_power_of_two() && th.is_power_of_two();
                    let tw_mask = tw - 1;
                    let th_mask = th - 1;
                    let tex_pixels = &tex.pixels;
                    let alb_r_255 = alb_r * (1.0 / 255.0);
                    let alb_g_255 = alb_g * (1.0 / 255.0);
                    let alb_b_255 = alb_b * (1.0 / 255.0);

                    let duw_dx = db0_dx * s0.u_over_w + db1_dx * s1.u_over_w + db2_dx * s2.u_over_w;
                    let dvw_dx = db0_dx * s0.v_over_w + db1_dx * s1.v_over_w + db2_dx * s2.v_over_w;

                    for py in min_y..=max_y {
                        let row_offset = py as usize * self.width;
                        let mut b0 = b0_row;
                        let mut b1 = b1_row;
                        let mut b2 = b2_row;
                        let mut px = min_x;
                        while px <= max_x && !(b0 >= 0.0 && b1 >= 0.0 && b2 >= 0.0) {
                            b0 += db0_dx;
                            b1 += db1_dx;
                            b2 += db2_dx;
                            px += 1;
                        }
                        if px <= max_x {
                            let mut z = b0 * s0.ndc_z + b1 * s1.ndc_z + b2 * s2.ndc_z;
                            let mut inv_w = b0 * s0.inv_w + b1 * s1.inv_w + b2 * s2.inv_w;
                            let mut uw = b0 * s0.u_over_w + b1 * s1.u_over_w + b2 * s2.u_over_w;
                            let mut vw = b0 * s0.v_over_w + b1 * s1.v_over_w + b2 * s2.v_over_w;
                            let mut lr_ow =
                                b0 * s0.light_over_w[0] + b1 * s1.light_over_w[0] + b2 * s2.light_over_w[0];
                            let mut lg_ow =
                                b0 * s0.light_over_w[1] + b1 * s1.light_over_w[1] + b2 * s2.light_over_w[1];
                            let mut lb_ow =
                                b0 * s0.light_over_w[2] + b1 * s1.light_over_w[2] + b2 * s2.light_over_w[2];
                            let mut dist_ow = b0 * s0.dist_over_w + b1 * s1.dist_over_w + b2 * s2.dist_over_w;

                            while pow2_tex
                                && px + 7 <= max_x
                                && (b0 + db0_dx * 7.0) >= 0.0
                                && (b1 + db1_dx * 7.0) >= 0.0
                                && (b2 + db2_dx * 7.0) >= 0.0
                            {
                                let inv_w_end = inv_w + dinvw_dx * 8.0;
                                if inv_w <= 1e-7 || inv_w_end <= 1e-7 {
                                    break;
                                }
                                let w0s = 1.0 / inv_w;
                                let w1s = 1.0 / inv_w_end;

                                let uw1 = uw + duw_dx * 8.0;
                                let vw1 = vw + dvw_dx * 8.0;
                                let lr_ow1 = lr_ow + dlr_dx * 8.0;
                                let lg_ow1 = lg_ow + dlg_dx * 8.0;
                                let lb_ow1 = lb_ow + dlb_dx * 8.0;
                                let dist_ow1 = dist_ow + ddist_dx * 8.0;

                                let u0 = uw * w0s * tw_f;
                                let v0 = vw * w0s * th_f;
                                let u1 = uw1 * w1s * tw_f;
                                let v1 = vw1 * w1s * th_f;
                                let du = (u1 - u0) * 0.125;
                                let dv = (v1 - v0) * 0.125;

                                let lr0 = lr_ow * w0s * alb_r_255;
                                let lg0 = lg_ow * w0s * alb_g_255;
                                let lb0 = lb_ow * w0s * alb_b_255;
                                let lr1 = lr_ow1 * w1s * alb_r_255;
                                let lg1 = lg_ow1 * w1s * alb_g_255;
                                let lb1 = lb_ow1 * w1s * alb_b_255;
                                let dlr = (lr1 - lr0) * 0.125;
                                let dlg = (lg1 - lg0) * 0.125;
                                let dlb = (lb1 - lb0) * 0.125;

                                let fog0 = if fog.enabled {
                                    ((dist_ow * w0s - fog.start) * inv_fog_span).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                let fog1 = if fog.enabled {
                                    ((dist_ow1 * w1s - fog.start) * inv_fog_span).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                let dfog = (fog1 - fog0) * 0.125;

                                let mut cu = u0;
                                let mut cv = v0;
                                let mut clr = lr0;
                                let mut clg = lg0;
                                let mut clb = lb0;
                                let mut cfog = fog0;

                                for k in 0..8 {
                                    if z >= 0.0 && z <= 1.0 {
                                        let idx = row_offset + (px + k) as usize;
                                        if z < self.depth_buffer[idx] {
                                            let tx = (cu.floor() as i32 as isize as usize) & tw_mask;
                                            let ty = (cv.floor() as i32 as isize as usize) & th_mask;
                                            let tp = tex_pixels[ty * tw + tx];
                                            if (tp >> 24) != 0 {
                                                let tr = ((tp >> 16) & 0xFF) as f32;
                                                let tg = ((tp >> 8) & 0xFF) as f32;
                                                let tb = (tp & 0xFF) as f32;
                                                let mut r = tr * clr + em_r;
                                                let mut g = tg * clg + em_g;
                                                let mut b = tb * clb + em_b;
                                                if cfog > 0.0 {
                                                    r += (fog.color.r as f32 - r) * cfog;
                                                    g += (fog.color.g as f32 - g) * cfog;
                                                    b += (fog.color.b as f32 - b) * cfog;
                                                }
                                                self.depth_buffer[idx] = z;
                                                self.buffer[idx] = ((r.clamp(0.0, 255.0) as u32) << 16)
                                                    | ((g.clamp(0.0, 255.0) as u32) << 8)
                                                    | (b.clamp(0.0, 255.0) as u32);
                                            }
                                        }
                                    }
                                    z += dz_dx;
                                    cu += du;
                                    cv += dv;
                                    clr += dlr;
                                    clg += dlg;
                                    clb += dlb;
                                    cfog += dfog;
                                }

                                px += 8;
                                b0 += db0_dx * 8.0;
                                b1 += db1_dx * 8.0;
                                b2 += db2_dx * 8.0;
                                inv_w = inv_w_end;
                                uw = uw1;
                                vw = vw1;
                                lr_ow = lr_ow1;
                                lg_ow = lg_ow1;
                                lb_ow = lb_ow1;
                                dist_ow = dist_ow1;
                            }

                            while px <= max_x && b0 >= 0.0 && b1 >= 0.0 && b2 >= 0.0 {
                                if z >= 0.0 && z <= 1.0 {
                                    let idx = row_offset + px as usize;
                                    if z < self.depth_buffer[idx] && inv_w > 1e-7 {
                                        let w = 1.0 / inv_w;
                                        let tp = tex.sample_wrapped_u32(uw * w, vw * w);
                                        if (tp >> 24) != 0 {
                                            let tr = ((tp >> 16) & 0xFF) as f32;
                                            let tg = ((tp >> 8) & 0xFF) as f32;
                                            let tb = (tp & 0xFF) as f32;
                                            let mut r = tr * (lr_ow * w * alb_r_255) + em_r;
                                            let mut g = tg * (lg_ow * w * alb_g_255) + em_g;
                                            let mut b = tb * (lb_ow * w * alb_b_255) + em_b;
                                            if fog.enabled {
                                                let f_t = ((dist_ow * w - fog.start) * inv_fog_span).clamp(0.0, 1.0);
                                                r += (fog.color.r as f32 - r) * f_t;
                                                g += (fog.color.g as f32 - g) * f_t;
                                                b += (fog.color.b as f32 - b) * f_t;
                                            }
                                            self.depth_buffer[idx] = z;
                                            self.buffer[idx] = ((r.clamp(0.0, 255.0) as u32) << 16)
                                                | ((g.clamp(0.0, 255.0) as u32) << 8)
                                                | (b.clamp(0.0, 255.0) as u32);
                                        }
                                    }
                                }
                                px += 1;
                                b0 += db0_dx;
                                b1 += db1_dx;
                                b2 += db2_dx;
                                z += dz_dx;
                                inv_w += dinvw_dx;
                                uw += duw_dx;
                                vw += dvw_dx;
                                lr_ow += dlr_dx;
                                lg_ow += dlg_dx;
                                lb_ow += dlb_dx;
                                dist_ow += ddist_dx;
                            }
                        }
                        b0_row += db0_dy;
                        b1_row += db1_dy;
                        b2_row += db2_dy;
                    }
                } else {
                    for py in min_y..=max_y {
                        let row_offset = py as usize * self.width;
                        let mut b0 = b0_row;
                        let mut b1 = b1_row;
                        let mut b2 = b2_row;
                        let mut entered = false;
                        for px in min_x..=max_x {
                            if b0 >= 0.0 && b1 >= 0.0 && b2 >= 0.0 {
                                entered = true;
                                let z = b0 * s0.ndc_z + b1 * s1.ndc_z + b2 * s2.ndc_z;
                                if z >= 0.0 && z <= 1.0 {
                                    let idx = row_offset + px as usize;
                                    if z < self.depth_buffer[idx] {
                                        let inv_w = b0 * s0.inv_w + b1 * s1.inv_w + b2 * s2.inv_w;
                                        if inv_w > 1e-7 {
                                            let w = 1.0 / inv_w;

                                            let mut skip_tex = false;
                                            let (tex_r, tex_g, tex_b) =
                                                if let Some(ref tex) = material.texture {
                                                    let u = (b0 * s0.u_over_w
                                                        + b1 * s1.u_over_w
                                                        + b2 * s2.u_over_w)
                                                        * w;
                                                    let v = (b0 * s0.v_over_w
                                                        + b1 * s1.v_over_w
                                                        + b2 * s2.v_over_w)
                                                        * w;
                                                    let s = if material.bilinear {
                                                        tex.sample_bilinear(u, v)
                                                    } else {
                                                        tex.sample_wrapped(u, v)
                                                    };
                                                    if s.a == 0 {
                                                        skip_tex = true;
                                                        (0.0, 0.0, 0.0)
                                                    } else {
                                                        (
                                                            s.r as f32 / 255.0,
                                                            s.g as f32 / 255.0,
                                                            s.b as f32 / 255.0,
                                                        )
                                                    }
                                                } else {
                                                    (1.0, 1.0, 1.0)
                                                };

                                            if !skip_tex {
                                                let lr = (b0 * s0.light_over_w[0]
                                                    + b1 * s1.light_over_w[0]
                                                    + b2 * s2.light_over_w[0])
                                                    * w;
                                                let lg = (b0 * s0.light_over_w[1]
                                                    + b1 * s1.light_over_w[1]
                                                    + b2 * s2.light_over_w[1])
                                                    * w;
                                                let lb = (b0 * s0.light_over_w[2]
                                                    + b1 * s1.light_over_w[2]
                                                    + b2 * s2.light_over_w[2])
                                                    * w;

                                                let mut r = alb_r * tex_r * lr + em_r;
                                                let mut g = alb_g * tex_g * lg + em_g;
                                                let mut b = alb_b * tex_b * lb + em_b;

                                                let fres = if has_fresnel {
                                                    ((b0 * s0.fresnel_over_w
                                                        + b1 * s1.fresnel_over_w
                                                        + b2 * s2.fresnel_over_w)
                                                        * w)
                                                        .clamp(0.0, 0.75)
                                                } else {
                                                    0.0
                                                };
                                                if fres > 0.0 {
                                                    r += (175.0 - r) * fres;
                                                    g += (215.0 - g) * fres;
                                                    b += (245.0 - b) * fres;
                                                }

                                                if fog.enabled {
                                                    let dist = (b0 * s0.dist_over_w
                                                        + b1 * s1.dist_over_w
                                                        + b2 * s2.dist_over_w)
                                                        * w;
                                                    let f_t = ((dist - fog.start) * inv_fog_span).clamp(0.0, 1.0);
                                                    r += (fog.color.r as f32 - r) * f_t;
                                                    g += (fog.color.g as f32 - g) * f_t;
                                                    b += (fog.color.b as f32 - b) * f_t;
                                                }

                                                if is_translucent {
                                                    let alpha = (material.opacity + fres).clamp(0.08, 0.96);
                                                    let inv_a = 1.0 - alpha;
                                                    let bg = self.buffer[idx];
                                                    let bg_r = ((bg >> 16) & 0xFF) as f32;
                                                    let bg_g = ((bg >> 8) & 0xFF) as f32;
                                                    let bg_b = (bg & 0xFF) as f32;
                                                    let out_r = (r.clamp(0.0, 255.0) * alpha + bg_r * inv_a) as u32;
                                                    let out_g = (g.clamp(0.0, 255.0) * alpha + bg_g * inv_a) as u32;
                                                    let out_b = (b.clamp(0.0, 255.0) * alpha + bg_b * inv_a) as u32;
                                                    self.buffer[idx] = (out_r << 16) | (out_g << 8) | out_b;
                                                } else {
                                                    self.depth_buffer[idx] = z;
                                                    let final_r = r.clamp(0.0, 255.0) as u32;
                                                    let final_g = g.clamp(0.0, 255.0) as u32;
                                                    let final_b = b.clamp(0.0, 255.0) as u32;
                                                    self.buffer[idx] = (final_r << 16) | (final_g << 8) | final_b;
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if entered {
                                break;
                            }
                            b0 += db0_dx;
                            b1 += db1_dx;
                            b2 += db2_dx;
                        }
                        b0_row += db0_dy;
                        b1_row += db1_dy;
                        b2_row += db2_dy;
                    }
                }
            }
        }

        self.render_3d.scratch.world_pos = world_pos;
        self.render_3d.scratch.world_norm = world_norm;
        self.render_3d.scratch.vert_light = vert_light;
        self.render_3d.scratch.vert_fresnel = vert_fresnel;
    }

    fn draw_screen_line_depth(
        &mut self,
        x0: f32,
        y0: f32,
        z0: f32,
        x1: f32,
        y1: f32,
        z1: f32,
        color: Color,
    ) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 2048.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px = (x0 + dx * t).round() as i32;
            let py = (y0 + dy * t).round() as i32;
            if px < 0 || px >= self.width as i32 || py < 0 || py >= self.height as i32 {
                continue;
            }
            let z = z0 + (z1 - z0) * t;
            if z < 0.0 || z > 1.0 {
                continue;
            }
            let idx = py as usize * self.width + px as usize;
            if z <= self.depth_buffer[idx] + 1e-4 {
                self.depth_buffer[idx] = z;
                self.buffer[idx] = color.to_u32();
            }
        }
    }
}

#[inline]
fn clip_outcode(c: Vec4) -> u8 {
    let mut code = 0u8;
    if c.x + c.w < 0.0 {
        code |= 1;
    }
    if c.w - c.x < 0.0 {
        code |= 2;
    }
    if c.y + c.w < 0.0 {
        code |= 4;
    }
    if c.w - c.y < 0.0 {
        code |= 8;
    }
    if c.z < 0.0 {
        code |= 16;
    }
    if c.w - c.z < 0.0 {
        code |= 32;
    }
    code
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

#[inline]
fn lerp_vec4(a: Vec4, b: Vec4, t: f32) -> Vec4 {
    Vec4::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.z + (b.z - a.z) * t,
        a.w + (b.w - a.w) * t,
    )
}

#[inline]
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::rgb(
        (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
    )
}

#[inline]
fn fast_specular_pow(x: f32, shininess: f32) -> f32 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x8 = x4 * x4;
    if shininess < 12.0 {
        x8
    } else if shininess < 24.0 {
        x8 * x8
    } else if shininess < 48.0 {
        let x16 = x8 * x8;
        x16 * x16
    } else {
        let x16 = x8 * x8;
        let x32 = x16 * x16;
        x32 * x32
    }
}

fn evaluate_lighting(
    world_pos: Vec3,
    world_normal: Vec3,
    vert_color: Color,
    cam_pos: Vec3,
    material: &Material3D,
    ambient_rgb: [f32; 3],
    norm_dir_lights: &[DirectionalLight],
    point_lights: &[PointLight],
) -> [f32; 3] {
    let vc = [
        vert_color.r as f32 / 255.0,
        vert_color.g as f32 / 255.0,
        vert_color.b as f32 / 255.0,
    ];
    if material.unlit {
        return vc;
    }

    let n = if world_normal.length_squared() > 1e-6 {
        world_normal.normalized()
    } else {
        Vec3::UP
    };
    let view_dir = (cam_pos - world_pos).normalized();

    let mut acc_r = ambient_rgb[0] * material.ambient;
    let mut acc_g = ambient_rgb[1] * material.ambient;
    let mut acc_b = ambient_rgb[2] * material.ambient;

    for dl in norm_dir_lights {
        let light_dir = dl.direction;
        let ndotl = n.dot(light_dir).max(0.0);
        if ndotl > 0.0 || material.specular > 0.0 {
            let diff = ndotl * material.diffuse * dl.intensity;
            let spec = if ndotl > 0.0 && material.specular > 0.0 {
                let half_v = (light_dir + view_dir).normalized();
                fast_specular_pow(n.dot(half_v).max(0.0), material.shininess)
                    * material.specular
                    * dl.intensity
            } else {
                0.0
            };
            let lr = dl.color.r as f32 / 255.0;
            let lg = dl.color.g as f32 / 255.0;
            let lb = dl.color.b as f32 / 255.0;
            acc_r += lr * diff + lr * spec;
            acc_g += lg * diff + lg * spec;
            acc_b += lb * diff + lb * spec;
        }
    }

    for pl in point_lights {
        if pl.range <= 1e-4 {
            continue;
        }
        let to_light = pl.position - world_pos;
        let dist_sq = to_light.length_squared();
        let range_sq = pl.range * pl.range;
        if dist_sq >= range_sq {
            continue;
        }
        let dist = dist_sq.sqrt();
        let fall = 1.0 - (dist / pl.range);
        let atten = fall * fall * pl.intensity;
        let light_dir = if dist > 1e-5 {
            to_light / dist
        } else {
            Vec3::UP
        };
        let ndotl = n.dot(light_dir).max(0.0);
        let diff = ndotl * material.diffuse * atten;
        let spec = if ndotl > 0.0 && material.specular > 0.0 {
            let half_v = (light_dir + view_dir).normalized();
            fast_specular_pow(n.dot(half_v).max(0.0), material.shininess)
                * material.specular
                * atten
        } else {
            0.0
        };
        let lr = pl.color.r as f32 / 255.0;
        let lg = pl.color.g as f32 / 255.0;
        let lb = pl.color.b as f32 / 255.0;
        acc_r += lr * diff + lr * spec;
        acc_g += lg * diff + lg * spec;
        acc_b += lb * diff + lb * spec;
    }

    [
        (acc_r * vc[0]).min(2.0),
        (acc_g * vc[1]).min(2.0),
        (acc_b * vc[2]).min(2.0),
    ]
}

/// Clips a triangle against the near plane (`clip.z >= 0.0` and `clip.w >= 1e-4`), returning 0..=2 triangles.
fn clip_triangle_near(v0: ClipVertex, v1: ClipVertex, v2: ClipVertex) -> Vec<[ClipVertex; 3]> {
    let verts = [v0, v1, v2];
    let inside = [
        v0.clip.z >= 0.0 && v0.clip.w >= 1e-4,
        v1.clip.z >= 0.0 && v1.clip.w >= 1e-4,
        v2.clip.z >= 0.0 && v2.clip.w >= 1e-4,
    ];

    let mut out = Vec::with_capacity(4);
    for i in 0..3 {
        let j = (i + 1) % 3;
        let a = &verts[i];
        let b = &verts[j];
        let a_in = inside[i];
        let b_in = inside[j];

        if a_in {
            out.push(*a);
        }
        if a_in != b_in {
            let denom = b.clip.z - a.clip.z;
            let t = if denom.abs() > 1e-7 {
                (-a.clip.z / denom).clamp(0.0, 1.0)
            } else {
                0.5
            };
            out.push(ClipVertex::lerp(a, b, t));
        }
    }

    if out.len() < 3 {
        Vec::new()
    } else if out.len() == 3 {
        vec![[out[0], out[1], out[2]]]
    } else {
        vec![[out[0], out[1], out[2]], [out[0], out[2], out[3]]]
    }
}

fn project_clip_tri(tri: [ClipVertex; 3], w_f: f32, h_f: f32) -> Option<[ScreenVertex; 3]> {
    let mut out = [ScreenVertex {
        sx: 0.0,
        sy: 0.0,
        ndc_z: 0.0,
        inv_w: 1.0,
        u_over_w: 0.0,
        v_over_w: 0.0,
        light_over_w: [0.0; 3],
        dist_over_w: 0.0,
        fresnel_over_w: 0.0,
    }; 3];

    for (idx, cv) in tri.iter().enumerate() {
        if cv.clip.w <= 1e-5 {
            return None;
        }
        let inv_w = 1.0 / cv.clip.w;
        let ndc_x = cv.clip.x * inv_w;
        let ndc_y = cv.clip.y * inv_w;
        let ndc_z = cv.clip.z * inv_w;

        out[idx] = ScreenVertex {
            sx: (ndc_x + 1.0) * 0.5 * w_f,
            sy: (1.0 - ndc_y) * 0.5 * h_f,
            ndc_z,
            inv_w,
            u_over_w: cv.uv.x * inv_w,
            v_over_w: cv.uv.y * inv_w,
            light_over_w: [
                cv.light[0] * inv_w,
                cv.light[1] * inv_w,
                cv.light[2] * inv_w,
            ],
            dist_over_w: cv.cam_dist * inv_w,
            fresnel_over_w: cv.fresnel * inv_w,
        };
    }

    // Coarse frustum reject if all 3 vertices lie completely outside the same NDC side
    if (out[0].sx < 0.0 && out[1].sx < 0.0 && out[2].sx < 0.0)
        || (out[0].sx >= w_f && out[1].sx >= w_f && out[2].sx >= w_f)
        || (out[0].sy < 0.0 && out[1].sy < 0.0 && out[2].sy < 0.0)
        || (out[0].sy >= h_f && out[1].sy >= h_f && out[2].sy >= h_f)
        || (out[0].ndc_z > 1.0 && out[1].ndc_z > 1.0 && out[2].ndc_z > 1.0)
    {
        return None;
    }

    Some(out)
}
