use crate::math::{Mat4, Vec2, Vec3};
use crate::physics::WaterVolume3D;
use crate::render::{Canvas, Color, Material3D, Mesh3D, ShadingMode, Vertex3D};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

/// Animated translucent 3D water surface driven by `WaterVolume3D` waves & ripples.
pub struct Water3D {
    name: String,
    pub volume: WaterVolume3D,
    pub shallow_color: Color,
    pub deep_color: Color,
    pub opacity: f32,
    pub subdivisions: usize,
    pub elapsed_time: f32,
    mesh: Mesh3D,
    material: Material3D,
}

impl Water3D {
    pub fn new(name: &str, size: Vec3) -> Self {
        let half = size.abs() * 0.5;
        let mut volume = WaterVolume3D::new(Vec3::ZERO, half);
        volume.wave_amplitude = 0.12;
        let mut node = Self {
            name: name.to_string(),
            volume,
            shallow_color: Color::rgb(46, 168, 206),
            deep_color: Color::rgb(16, 72, 118),
            opacity: 0.68,
            subdivisions: 16,
            elapsed_time: 0.0,
            mesh: Mesh3D::plane(size.x.max(0.5), size.z.max(0.5), 16, 16, 2.0),
            material: Material3D {
                albedo: Color::WHITE,
                opacity: 0.68,
                fresnel: 0.35,
                specular: 0.9,
                shininess: 48.0,
                double_sided: true,
                shading: ShadingMode::Gouraud,
                ..Default::default()
            },
        };
        node.rebuild_mesh(Vec3::ZERO);
        node
    }

    pub fn rebuild_mesh(&mut self, world_offset: Vec3) {
        let sx = self.subdivisions.max(4);
        let sz = self.subdivisions.max(4);
        let cols = sx + 1;
        let rows = sz + 1;
        let width = self.volume.half_extents.x * 2.0;
        let depth = self.volume.half_extents.z * 2.0;
        let base_y = self.volume.half_extents.y;
        let amp = self.volume.wave_amplitude.max(0.01);

        let mut vertices = Vec::with_capacity(cols * rows);
        for iz in 0..rows {
            let tz = iz as f32 / sz as f32;
            let lz = (tz - 0.5) * depth;
            for ix in 0..cols {
                let tx = ix as f32 / sx as f32;
                let lx = (tx - 0.5) * width;
                let wx = world_offset.x + lx;
                let wz = world_offset.z + lz;
                let surface_y = self.volume.surface_height(wx, wz, self.elapsed_time);
                let dy = surface_y - self.volume.base_surface_y();
                let normal = self.volume.surface_normal(wx, wz, self.elapsed_time);

                let crest_t = ((dy / amp) * 0.5 + 0.5).clamp(0.0, 1.0);
                let mut col = lerp_rgb(self.deep_color, self.shallow_color, crest_t);
                if crest_t > 0.78 {
                    let foam = ((crest_t - 0.78) / 0.22).clamp(0.0, 1.0) * 0.55;
                    col = lerp_rgb(col, Color::rgb(228, 246, 255), foam);
                }

                vertices.push(Vertex3D::new(
                    Vec3::new(lx, base_y + dy, lz),
                    normal,
                    Vec2::new(tx * 2.0, tz * 2.0),
                    col,
                ));
            }
        }

        let mut indices = Vec::with_capacity(sx * sz * 2);
        for iz in 0..sz {
            for ix in 0..sx {
                let a = iz * cols + ix;
                let b = a + 1;
                let c = (iz + 1) * cols + ix;
                let d = c + 1;
                indices.push([a, c, d]);
                indices.push([a, d, b]);
            }
        }

        self.mesh = Mesh3D::new(vertices, indices);
        self.material.opacity = self.opacity.clamp(0.1, 0.98);
    }
}

#[inline]
fn lerp_rgb(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::rgb(
        (a.r as f32 + (b.r as f32 - a.r as f32) * t) as u8,
        (a.g as f32 + (b.g as f32 - a.g as f32) * t) as u8,
        (a.b as f32 + (b.b as f32 - a.b as f32) * t) as u8,
    )
}

impl ReflectNode for Water3D {
    fn class_name(&self) -> &str {
        "Water3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            (
                "size",
                PropType::Vec3,
                PropValue::Vec3(self.volume.half_extents * 2.0),
            ),
            (
                "wave_amplitude",
                PropType::Float,
                PropValue::Float(self.volume.wave_amplitude),
            ),
            (
                "wave_speed",
                PropType::Float,
                PropValue::Float(self.volume.wave_speed),
            ),
            (
                "density",
                PropType::Float,
                PropValue::Float(self.volume.density),
            ),
            (
                "flow_velocity",
                PropType::Vec3,
                PropValue::Vec3(self.volume.flow_velocity),
            ),
            (
                "water_color",
                PropType::Color,
                PropValue::Color(self.shallow_color),
            ),
            (
                "deep_color",
                PropType::Color,
                PropValue::Color(self.deep_color),
            ),
            ("opacity", PropType::Float, PropValue::Float(self.opacity)),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "size" => {
                let s = value
                    .as_vec3()
                    .ok_or_else(|| "size must be Vec3".to_string())?;
                self.volume.half_extents = Vec3::new(
                    (s.x * 0.5).abs().max(0.25),
                    (s.y * 0.5).abs().max(0.1),
                    (s.z * 0.5).abs().max(0.25),
                );
                self.rebuild_mesh(self.volume.center);
                Ok(())
            }
            "wave_amplitude" => {
                self.volume.wave_amplitude = value
                    .as_float()
                    .ok_or_else(|| "wave_amplitude must be Float".to_string())?
                    .clamp(0.0, 2.0);
                Ok(())
            }
            "wave_speed" => {
                self.volume.wave_speed = value
                    .as_float()
                    .ok_or_else(|| "wave_speed must be Float".to_string())?
                    .clamp(0.0, 10.0);
                Ok(())
            }
            "density" => {
                self.volume.density = value
                    .as_float()
                    .ok_or_else(|| "density must be Float".to_string())?
                    .max(10.0);
                Ok(())
            }
            "flow_velocity" => {
                self.volume.flow_velocity = value
                    .as_vec3()
                    .ok_or_else(|| "flow_velocity must be Vec3".to_string())?;
                Ok(())
            }
            "water_color" => {
                self.shallow_color = value
                    .as_color()
                    .ok_or_else(|| "water_color must be Color".to_string())?;
                self.rebuild_mesh(self.volume.center);
                Ok(())
            }
            "deep_color" => {
                self.deep_color = value
                    .as_color()
                    .ok_or_else(|| "deep_color must be Color".to_string())?;
                self.rebuild_mesh(self.volume.center);
                Ok(())
            }
            "opacity" => {
                self.opacity = value
                    .as_float()
                    .ok_or_else(|| "opacity must be Float".to_string())?
                    .clamp(0.1, 0.98);
                self.material.opacity = self.opacity;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Water3D", name)),
        }
    }
}

impl Node for Water3D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn process(&mut self, ctx: &mut NodeContext, delta: f32) {
        self.elapsed_time += delta;
        let wp = ctx.my_global_position_3d();
        self.volume.center = wp;
        self.rebuild_mesh(wp);
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let wp = ctx.my_global_position_3d();
        if (wp - self.volume.center).length_squared() > 1e-6 {
            self.volume.center = wp;
            self.rebuild_mesh(wp);
        }
        let model = Mat4::from_translation(wp);
        canvas.draw_mesh_3d(&self.mesh, &model, &self.material);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_reflect(&self) -> Option<&dyn ReflectNode> {
        Some(self)
    }

    fn as_reflect_mut(&mut self) -> Option<&mut dyn ReflectNode> {
        Some(self)
    }
}
