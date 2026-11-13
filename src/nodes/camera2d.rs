use crate::render::Canvas;
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

pub struct Camera2D {
    name: String,
    pub zoom: f32,
    pub smoothing_enabled: bool,
    pub smoothing_speed: f32,
    pub is_current: bool,
}

impl Camera2D {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            zoom: 1.0,
            smoothing_enabled: false,
            smoothing_speed: 5.0,
            is_current: true,
        }
    }
}

impl ReflectNode for Camera2D {
    fn class_name(&self) -> &str {
        "Camera2D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("zoom", PropType::Float, PropValue::Float(self.zoom)),
            (
                "smoothing_enabled",
                PropType::Bool,
                PropValue::Bool(self.smoothing_enabled),
            ),
            (
                "smoothing_speed",
                PropType::Float,
                PropValue::Float(self.smoothing_speed),
            ),
            (
                "is_current",
                PropType::Bool,
                PropValue::Bool(self.is_current),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "zoom" => {
                self.zoom = value
                    .as_float()
                    .ok_or_else(|| "zoom must be Float".to_string())?;
                Ok(())
            }
            "smoothing_enabled" => {
                self.smoothing_enabled = value
                    .as_bool()
                    .ok_or_else(|| "smoothing_enabled must be Bool".to_string())?;
                Ok(())
            }
            "smoothing_speed" => {
                self.smoothing_speed = value
                    .as_float()
                    .ok_or_else(|| "smoothing_speed must be Float".to_string())?;
                Ok(())
            }
            "is_current" => {
                self.is_current = value
                    .as_bool()
                    .ok_or_else(|| "is_current must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Camera2D", name)),
        }
    }
}

impl Node for Camera2D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn process(&mut self, ctx: &mut NodeContext, delta: f32) {
        let _ = (ctx, delta);
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        if !self.is_current || canvas.camera_override.is_some() {
            return;
        }

        let target_pos = ctx.my_global_position();
        if self.smoothing_enabled {
            let dt = ctx.delta();
            let weight = (self.smoothing_speed * dt).clamp(0.0, 1.0);
            canvas.camera_offset = canvas.camera_offset.lerp(target_pos, weight);
        } else {
            canvas.camera_offset = target_pos;
        }
        canvas.camera_zoom = self.zoom;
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
