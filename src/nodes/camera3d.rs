use crate::math::{Mat4, Vec3};
use crate::render::CameraState3D;
use crate::scene::{Node, PropType, PropValue, ReflectNode};
use std::any::Any;

/// Perspective 3D camera node.
pub struct Camera3D {
    name: String,
    pub fov_deg: f32,
    pub near: f32,
    pub far: f32,
    pub active: bool,
    pub use_look_at: bool,
    pub look_at_target: Vec3,
}

impl Camera3D {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            fov_deg: 65.0,
            near: 0.1,
            far: 200.0,
            active: true,
            use_look_at: false,
            look_at_target: Vec3::ZERO,
        }
    }

    pub fn build_camera_state(&self, global_matrix: &Mat4, aspect: f32) -> CameraState3D {
        let fov_rad = self.fov_deg.clamp(15.0, 140.0).to_radians();
        let near = self.near.max(0.01);
        let far = self.far.max(near + 1.0);
        if self.use_look_at {
            CameraState3D::from_look_at(
                global_matrix.translation(),
                self.look_at_target,
                Vec3::UP,
                fov_rad,
                aspect,
                near,
                far,
            )
        } else {
            CameraState3D::from_matrix(global_matrix, fov_rad, aspect, near, far)
        }
    }
}

impl ReflectNode for Camera3D {
    fn class_name(&self) -> &str {
        "Camera3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("fov_deg", PropType::Float, PropValue::Float(self.fov_deg)),
            ("near", PropType::Float, PropValue::Float(self.near)),
            ("far", PropType::Float, PropValue::Float(self.far)),
            ("active", PropType::Bool, PropValue::Bool(self.active)),
            (
                "use_look_at",
                PropType::Bool,
                PropValue::Bool(self.use_look_at),
            ),
            (
                "look_at_target",
                PropType::Vec3,
                PropValue::Vec3(self.look_at_target),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "fov_deg" => {
                self.fov_deg = value
                    .as_float()
                    .ok_or_else(|| "fov_deg must be Float".to_string())?
                    .clamp(15.0, 140.0);
                Ok(())
            }
            "near" => {
                self.near = value
                    .as_float()
                    .ok_or_else(|| "near must be Float".to_string())?
                    .max(0.01);
                Ok(())
            }
            "far" => {
                self.far = value
                    .as_float()
                    .ok_or_else(|| "far must be Float".to_string())?
                    .max(1.0);
                Ok(())
            }
            "active" => {
                self.active = value
                    .as_bool()
                    .ok_or_else(|| "active must be Bool".to_string())?;
                Ok(())
            }
            "use_look_at" => {
                self.use_look_at = value
                    .as_bool()
                    .ok_or_else(|| "use_look_at must be Bool".to_string())?;
                Ok(())
            }
            "look_at_target" => {
                self.look_at_target = value
                    .as_vec3()
                    .ok_or_else(|| "look_at_target must be Vec3".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Camera3D", name)),
        }
    }
}

impl Node for Camera3D {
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
