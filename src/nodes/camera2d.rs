use crate::render::Canvas;
use crate::scene::{Node, NodeContext};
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
        if !self.is_current {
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
}
