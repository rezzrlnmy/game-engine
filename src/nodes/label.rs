use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext};
use std::any::Any;

pub struct Label {
    name: String,
    pub text: String,
    pub color: Color,
    pub scale: usize,
    pub screen_space: bool,
}

impl Label {
    pub fn new(name: &str, text: &str) -> Self {
        Self {
            name: name.to_string(),
            text: text.to_string(),
            color: Color::WHITE,
            scale: 1,
            screen_space: true,
        }
    }

    pub fn with_style(mut self, color: Color, scale: usize, screen_space: bool) -> Self {
        self.color = color;
        self.scale = scale;
        self.screen_space = screen_space;
        self
    }
}

impl Node for Label {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn draw(&mut self, ctx: &mut NodeContext, canvas: &mut Canvas) {
        let pos = if self.screen_space {
            ctx.my_position()
        } else {
            let global_pos = ctx.my_global_position();
            canvas.world_to_screen(global_pos)
        };

        canvas.draw_text(&self.text, pos, self.color, self.scale);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
