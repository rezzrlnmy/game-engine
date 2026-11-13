use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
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

impl ReflectNode for Label {
    fn class_name(&self) -> &str {
        "Label"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("text", PropType::String, PropValue::String(self.text.clone())),
            ("color", PropType::Color, PropValue::Color(self.color)),
            ("scale", PropType::Int, PropValue::Int(self.scale as i64)),
            (
                "screen_space",
                PropType::Bool,
                PropValue::Bool(self.screen_space),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "text" => {
                self.text = value
                    .as_string()
                    .ok_or_else(|| "text must be String".to_string())?
                    .to_string();
                Ok(())
            }
            "color" => {
                self.color = value
                    .as_color()
                    .ok_or_else(|| "color must be Color".to_string())?;
                Ok(())
            }
            "scale" => {
                let s = value
                    .as_int()
                    .ok_or_else(|| "scale must be Int".to_string())?;
                self.scale = s.max(1) as usize;
                Ok(())
            }
            "screen_space" => {
                self.screen_space = value
                    .as_bool()
                    .ok_or_else(|| "screen_space must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Label", name)),
        }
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

    fn as_reflect(&self) -> Option<&dyn ReflectNode> {
        Some(self)
    }

    fn as_reflect_mut(&mut self) -> Option<&mut dyn ReflectNode> {
        Some(self)
    }
}
