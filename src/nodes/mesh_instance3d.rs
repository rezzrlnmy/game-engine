use crate::math::Vec2;
use crate::render::{Canvas, Color, Material3D, Mesh3D, Texture};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;
use std::rc::Rc;

/// Renders a 3D mesh with a `Material3D` at its hierarchical 3D transform.
pub struct MeshInstance3D {
    name: String,
    pub mesh_type: String,
    pub mesh: Mesh3D,
    pub material: Material3D,
    pub texture_path: Option<String>,
    pub cast_shadow: bool,
}

impl MeshInstance3D {
    pub fn new(name: &str, mesh_type: &str, color: Color) -> Self {
        Self {
            name: name.to_string(),
            mesh_type: mesh_type.to_string(),
            mesh: Mesh3D::from_preset(mesh_type),
            material: Material3D::solid(color),
            texture_path: None,
            cast_shadow: true,
        }
    }

    pub fn from_mesh(name: &str, mesh: Mesh3D, material: Material3D) -> Self {
        Self {
            name: name.to_string(),
            mesh_type: "custom".to_string(),
            mesh,
            material,
            texture_path: None,
            cast_shadow: true,
        }
    }

    pub fn set_texture_source(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            self.texture_path = None;
            self.material.texture = None;
            return;
        }
        self.texture_path = Some(trimmed.to_string());
        if let Some(proc_tex) = Texture::from_procedural(trimmed) {
            self.material.texture = Some(Rc::new(proc_tex));
        } else if let Ok(file_tex) = Texture::load_from_file(trimmed) {
            self.material.texture = Some(Rc::new(file_tex));
        } else {
            self.material.texture = None;
        }
    }
}

impl ReflectNode for MeshInstance3D {
    fn class_name(&self) -> &str {
        "MeshInstance3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            (
                "mesh_type",
                PropType::String,
                PropValue::String(self.mesh_type.clone()),
            ),
            ("color", PropType::Color, PropValue::Color(self.material.albedo)),
            (
                "texture_path",
                PropType::String,
                PropValue::String(self.texture_path.clone().unwrap_or_default()),
            ),
            (
                "uv_scale",
                PropType::Vec2,
                PropValue::Vec2(self.material.uv_scale),
            ),
            (
                "emissive",
                PropType::Color,
                PropValue::Color(self.material.emissive),
            ),
            (
                "specular",
                PropType::Float,
                PropValue::Float(self.material.specular),
            ),
            ("unlit", PropType::Bool, PropValue::Bool(self.material.unlit)),
            (
                "wireframe",
                PropType::Bool,
                PropValue::Bool(self.material.wireframe),
            ),
            (
                "double_sided",
                PropType::Bool,
                PropValue::Bool(self.material.double_sided),
            ),
            (
                "cast_shadow",
                PropType::Bool,
                PropValue::Bool(self.cast_shadow),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "mesh_type" => {
                let s = value
                    .as_string()
                    .ok_or_else(|| "mesh_type must be String".to_string())?
                    .to_string();
                self.mesh = Mesh3D::from_preset(&s);
                self.mesh_type = s;
                Ok(())
            }
            "color" => {
                self.material.albedo = value
                    .as_color()
                    .ok_or_else(|| "color must be Color".to_string())?;
                Ok(())
            }
            "texture_path" => {
                let s = value
                    .as_string()
                    .ok_or_else(|| "texture_path must be String".to_string())?
                    .to_string();
                self.set_texture_source(&s);
                Ok(())
            }
            "uv_scale" => {
                let v = value
                    .as_vec2()
                    .ok_or_else(|| "uv_scale must be Vec2".to_string())?;
                self.material.uv_scale = Vec2::new(v.x.max(0.01), v.y.max(0.01));
                Ok(())
            }
            "emissive" => {
                self.material.emissive = value
                    .as_color()
                    .ok_or_else(|| "emissive must be Color".to_string())?;
                Ok(())
            }
            "specular" => {
                self.material.specular = value
                    .as_float()
                    .ok_or_else(|| "specular must be Float".to_string())?
                    .clamp(0.0, 4.0);
                Ok(())
            }
            "unlit" => {
                self.material.unlit = value
                    .as_bool()
                    .ok_or_else(|| "unlit must be Bool".to_string())?;
                Ok(())
            }
            "wireframe" => {
                self.material.wireframe = value
                    .as_bool()
                    .ok_or_else(|| "wireframe must be Bool".to_string())?;
                Ok(())
            }
            "double_sided" => {
                self.material.double_sided = value
                    .as_bool()
                    .ok_or_else(|| "double_sided must be Bool".to_string())?;
                Ok(())
            }
            "cast_shadow" => {
                self.cast_shadow = value
                    .as_bool()
                    .ok_or_else(|| "cast_shadow must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for MeshInstance3D", name)),
        }
    }
}

impl Node for MeshInstance3D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let model = ctx.my_global_matrix_3d();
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
