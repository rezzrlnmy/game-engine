use super::character_body3d::draw_aabb_wireframe;
use crate::math::Vec3;
use crate::physics::{check_collision_3d, Shape3D};
use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

/// Static/solid 3D collision volume.
pub struct Collider3D {
    name: String,
    pub shape: Shape3D,
    pub is_solid: bool,
    pub debug_draw: bool,
}

impl Collider3D {
    pub fn new(name: &str, shape: Shape3D) -> Self {
        Self {
            name: name.to_string(),
            shape,
            is_solid: true,
            debug_draw: false,
        }
    }
}

impl ReflectNode for Collider3D {
    fn class_name(&self) -> &str {
        "Collider3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("shape", PropType::Shape3D, PropValue::Shape3D(self.shape)),
            ("is_solid", PropType::Bool, PropValue::Bool(self.is_solid)),
            (
                "debug_draw",
                PropType::Bool,
                PropValue::Bool(self.debug_draw),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "shape" => {
                self.shape = value
                    .as_shape_3d()
                    .ok_or_else(|| "shape must be Shape3D".to_string())?;
                Ok(())
            }
            "is_solid" => {
                self.is_solid = value
                    .as_bool()
                    .ok_or_else(|| "is_solid must be Bool".to_string())?;
                Ok(())
            }
            "debug_draw" => {
                self.debug_draw = value
                    .as_bool()
                    .ok_or_else(|| "debug_draw must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Collider3D", name)),
        }
    }
}

impl Node for Collider3D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        if !self.debug_draw {
            return;
        }
        let pos = ctx.my_global_position_3d();
        let aabb = self.shape.bounding_aabb(pos);
        draw_aabb_wireframe(canvas, aabb.min, aabb.max, Color::GREEN);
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

/// 3D trigger/detection volume.
pub struct Area3D {
    name: String,
    pub shape: Shape3D,
    pub monitoring: bool,
    pub overlapping: bool,
    pub debug_draw: bool,
}

impl Area3D {
    pub fn new(name: &str, shape: Shape3D) -> Self {
        Self {
            name: name.to_string(),
            shape,
            monitoring: true,
            overlapping: false,
            debug_draw: false,
        }
    }

    pub fn check_overlap(&self, self_pos: Vec3, other_pos: Vec3, other_shape: &Shape3D) -> bool {
        self.monitoring && check_collision_3d(self_pos, &self.shape, other_pos, other_shape).is_some()
    }
}

impl ReflectNode for Area3D {
    fn class_name(&self) -> &str {
        "Area3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("shape", PropType::Shape3D, PropValue::Shape3D(self.shape)),
            (
                "monitoring",
                PropType::Bool,
                PropValue::Bool(self.monitoring),
            ),
            (
                "overlapping",
                PropType::Bool,
                PropValue::Bool(self.overlapping),
            ),
            (
                "debug_draw",
                PropType::Bool,
                PropValue::Bool(self.debug_draw),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "shape" => {
                self.shape = value
                    .as_shape_3d()
                    .ok_or_else(|| "shape must be Shape3D".to_string())?;
                Ok(())
            }
            "monitoring" => {
                self.monitoring = value
                    .as_bool()
                    .ok_or_else(|| "monitoring must be Bool".to_string())?;
                Ok(())
            }
            "overlapping" => {
                self.overlapping = value
                    .as_bool()
                    .ok_or_else(|| "overlapping must be Bool".to_string())?;
                Ok(())
            }
            "debug_draw" => {
                self.debug_draw = value
                    .as_bool()
                    .ok_or_else(|| "debug_draw must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Area3D", name)),
        }
    }
}

impl Node for Area3D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        if !self.debug_draw {
            return;
        }
        let pos = ctx.my_global_position_3d();
        let aabb = self.shape.bounding_aabb(pos);
        let col = if self.overlapping {
            Color::RED
        } else {
            Color::YELLOW
        };
        draw_aabb_wireframe(canvas, aabb.min, aabb.max, col);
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
