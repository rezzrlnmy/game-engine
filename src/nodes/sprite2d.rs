use crate::math::{Rect2, Vec2};
use crate::render::{Canvas, Color, Texture};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

pub struct Sprite2D {
    name: String,
    pub size: Vec2,
    pub color: Color,
    pub offset: Vec2,
    pub centered: bool,
    pub texture_path: Option<String>,
    pub texture: Option<Texture>,
}

impl Sprite2D {
    pub fn new(name: &str, size: Vec2, color: Color) -> Self {
        Self {
            name: name.to_string(),
            size,
            color,
            offset: Vec2::ZERO,
            centered: true,
            texture_path: None,
            texture: None,
        }
    }

    pub fn with_texture(name: &str, size: Vec2, texture_path: &str) -> Self {
        let mut sprite = Self::new(name, size, Color::WHITE);
        sprite.set_texture_path(Some(texture_path.to_string()));
        sprite
    }

    pub fn set_texture_path(&mut self, path: Option<String>) {
        if let Some(ref p) = path {
            if let Ok(tex) = Texture::load_from_file(p) {
                self.texture = Some(tex);
            } else {
                self.texture = None;
            }
        } else {
            self.texture = None;
        }
        self.texture_path = path;
    }

    pub fn set_texture(&mut self, texture: Texture) {
        self.texture = Some(texture);
    }
}

impl ReflectNode for Sprite2D {
    fn class_name(&self) -> &str {
        "Sprite2D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("size", PropType::Vec2, PropValue::Vec2(self.size)),
            ("color", PropType::Color, PropValue::Color(self.color)),
            ("offset", PropType::Vec2, PropValue::Vec2(self.offset)),
            ("centered", PropType::Bool, PropValue::Bool(self.centered)),
            (
                "texture_path",
                PropType::String,
                PropValue::String(self.texture_path.clone().unwrap_or_default()),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "size" => {
                self.size = value
                    .as_vec2()
                    .ok_or_else(|| "size must be Vec2".to_string())?;
                Ok(())
            }
            "color" => {
                self.color = value
                    .as_color()
                    .ok_or_else(|| "color must be Color".to_string())?;
                Ok(())
            }
            "offset" => {
                self.offset = value
                    .as_vec2()
                    .ok_or_else(|| "offset must be Vec2".to_string())?;
                Ok(())
            }
            "centered" => {
                self.centered = value
                    .as_bool()
                    .ok_or_else(|| "centered must be Bool".to_string())?;
                Ok(())
            }
            "texture_path" => {
                let s = value
                    .as_string()
                    .ok_or_else(|| "texture_path must be String".to_string())?;
                if s.is_empty() {
                    self.texture_path = None;
                    self.texture = None;
                } else {
                    self.set_texture_path(Some(s.to_string()));
                }
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Sprite2D", name)),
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
        let dest_rect = Rect2::new(screen_top_left, screen_size);

        // Lazy load texture from texture_path if not loaded yet
        if self.texture.is_none() {
            if let Some(ref path) = self.texture_path {
                if let Ok(tex) = Texture::load_from_file(path) {
                    self.texture = Some(tex);
                }
            }
        }

        if let Some(ref tex) = self.texture {
            canvas.draw_texture(tex, dest_rect, None, self.color);
        } else {
            canvas.draw_rect(dest_rect, self.color, true);
        }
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
