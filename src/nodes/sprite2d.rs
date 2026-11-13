use crate::math::{Rect2, Vec2};
use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext};
use std::any::Any;

pub struct Sprite2D {
    name: String,
    pub size: Vec2,
    pub color: Color,
    pub offset: Vec2,
    pub centered: bool,
}

impl Sprite2D {
    pub fn new(name: &str, size: Vec2, color: Color) -> Self {
        Self {
            name: name.to_string(),
            size,
            color,
            offset: Vec2::ZERO,
            centered: true,
        }
    }
}

impl Node for Sprite2D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let global_pos = ctx.my_global_position();
        let top_left = if self.centered {
            global_pos - self.size * 0.5 + self.offset
        } else {
            global_pos + self.offset
        };

        // Convert world pos to screen pos
        let screen_top_left = canvas.world_to_screen(top_left);
        let screen_size = self.size * canvas.camera_zoom;

        canvas.draw_rect(
            Rect2::new(screen_top_left, screen_size),
            self.color,
            true,
        );
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
