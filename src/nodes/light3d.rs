use crate::math::{Mat4, Vec3};
use crate::render::{Color, DirectionalLight, PointLight};
use crate::scene::{Node, PropType, PropValue, ReflectNode};
use std::any::Any;

/// Infinite directional light source (sun/moon).
pub struct DirectionalLight3D {
    name: String,
    pub direction: Vec3,
    pub color: Color,
    pub intensity: f32,
}

impl DirectionalLight3D {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            direction: Vec3::new(-0.45, -1.0, -0.35).normalized(),
            color: Color::rgb(255, 246, 228),
            intensity: 1.0,
        }
    }

    pub fn to_render_light(&self, global_matrix: &Mat4) -> DirectionalLight {
        let dir = global_matrix.transform_vector(self.direction).normalized();
        DirectionalLight {
            direction: if dir.length_squared() > 1e-6 {
                dir
            } else {
                Vec3::DOWN
            },
            color: self.color,
            intensity: self.intensity,
        }
    }
}

impl ReflectNode for DirectionalLight3D {
    fn class_name(&self) -> &str {
        "DirectionalLight3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            (
                "direction",
                PropType::Vec3,
                PropValue::Vec3(self.direction),
            ),
            ("color", PropType::Color, PropValue::Color(self.color)),
            (
                "intensity",
                PropType::Float,
                PropValue::Float(self.intensity),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "direction" => {
                let d = value
                    .as_vec3()
                    .ok_or_else(|| "direction must be Vec3".to_string())?;
                self.direction = if d.length_squared() > 1e-6 {
                    d.normalized()
                } else {
                    Vec3::DOWN
                };
                Ok(())
            }
            "color" => {
                self.color = value
                    .as_color()
                    .ok_or_else(|| "color must be Color".to_string())?;
                Ok(())
            }
            "intensity" => {
                self.intensity = value
                    .as_float()
                    .ok_or_else(|| "intensity must be Float".to_string())?
                    .max(0.0);
                Ok(())
            }
            _ => Err(format!(
                "Unknown property '{}' for DirectionalLight3D",
                name
            )),
        }
    }
}

impl Node for DirectionalLight3D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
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

/// Local omnidirectional point light source with quadratic falloff.
pub struct PointLight3D {
    name: String,
    pub color: Color,
    pub intensity: f32,
    pub range: f32,
}

impl PointLight3D {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            color: Color::rgb(255, 200, 120),
            intensity: 1.5,
            range: 12.0,
        }
    }

    pub fn to_render_light(&self, global_matrix: &Mat4) -> PointLight {
        PointLight {
            position: global_matrix.translation(),
            color: self.color,
            intensity: self.intensity,
            range: self.range,
        }
    }
}

impl ReflectNode for PointLight3D {
    fn class_name(&self) -> &str {
        "PointLight3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("color", PropType::Color, PropValue::Color(self.color)),
            (
                "intensity",
                PropType::Float,
                PropValue::Float(self.intensity),
            ),
            ("range", PropType::Float, PropValue::Float(self.range)),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "color" => {
                self.color = value
                    .as_color()
                    .ok_or_else(|| "color must be Color".to_string())?;
                Ok(())
            }
            "intensity" => {
                self.intensity = value
                    .as_float()
                    .ok_or_else(|| "intensity must be Float".to_string())?
                    .max(0.0);
                Ok(())
            }
            "range" => {
                self.range = value
                    .as_float()
                    .ok_or_else(|| "range must be Float".to_string())?
                    .max(0.1);
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for PointLight3D", name)),
        }
    }
}

impl Node for PointLight3D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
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
