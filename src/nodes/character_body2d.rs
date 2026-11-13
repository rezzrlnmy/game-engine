use crate::math::{Rect2, Vec2};
use crate::physics::{check_collision, Shape2D};
use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

pub struct CharacterBody2D {
    name: String,
    pub velocity: Vec2,
    pub shape: Shape2D,
    pub is_on_floor: bool,
    pub is_on_wall: bool,
    pub is_on_ceiling: bool,
    pub debug_draw: bool,
}

impl CharacterBody2D {
    pub fn new(name: &str, shape: Shape2D) -> Self {
        Self {
            name: name.to_string(),
            velocity: Vec2::ZERO,
            shape,
            is_on_floor: false,
            is_on_wall: false,
            is_on_ceiling: false,
            debug_draw: false,
        }
    }

    /// Godot-like move_and_slide
    pub fn move_and_slide(
        &mut self,
        ctx: &mut NodeContext,
        obstacles: &[(Vec2, Shape2D)],
    ) {
        let dt = ctx.physics_delta();
        let mut cur_pos = ctx.my_position();

        self.is_on_floor = false;
        self.is_on_wall = false;
        self.is_on_ceiling = false;

        // Perform movement in small steps to avoid tunneling
        let steps = 4;
        let step_dt = dt / steps as f32;

        for _ in 0..steps {
            cur_pos += self.velocity * step_dt;

            // Check and resolve collisions
            for (obs_pos, obs_shape) in obstacles {
                if let Some(col) = check_collision(cur_pos, &self.shape, *obs_pos, obs_shape) {
                    // Push out of collision
                    cur_pos += col.normal * col.depth;

                    // Slide velocity along collision normal
                    let normal_vel = self.velocity.dot(col.normal);
                    if normal_vel < 0.0 {
                        self.velocity -= col.normal * normal_vel;
                    }

                    // Check contact surface
                    if col.normal.y < -0.6 {
                        self.is_on_floor = true;
                    } else if col.normal.y > 0.6 {
                        self.is_on_ceiling = true;
                    }
                    if col.normal.x.abs() > 0.6 {
                        self.is_on_wall = true;
                    }
                }
            }
        }

        ctx.set_my_position(cur_pos);
    }
}

impl ReflectNode for CharacterBody2D {
    fn class_name(&self) -> &str {
        "CharacterBody2D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            (
                "velocity",
                PropType::Vec2,
                PropValue::Vec2(self.velocity),
            ),
            ("shape", PropType::Shape, PropValue::Shape(self.shape)),
            (
                "debug_draw",
                PropType::Bool,
                PropValue::Bool(self.debug_draw),
            ),
            (
                "is_on_floor",
                PropType::Bool,
                PropValue::Bool(self.is_on_floor),
            ),
            (
                "is_on_wall",
                PropType::Bool,
                PropValue::Bool(self.is_on_wall),
            ),
            (
                "is_on_ceiling",
                PropType::Bool,
                PropValue::Bool(self.is_on_ceiling),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "velocity" => {
                self.velocity = value
                    .as_vec2()
                    .ok_or_else(|| "velocity must be Vec2".to_string())?;
                Ok(())
            }
            "shape" => {
                self.shape = value
                    .as_shape()
                    .ok_or_else(|| "shape must be Shape2D".to_string())?;
                Ok(())
            }
            "debug_draw" => {
                self.debug_draw = value
                    .as_bool()
                    .ok_or_else(|| "debug_draw must be Bool".to_string())?;
                Ok(())
            }
            "is_on_floor" => {
                self.is_on_floor = value
                    .as_bool()
                    .ok_or_else(|| "is_on_floor must be Bool".to_string())?;
                Ok(())
            }
            "is_on_wall" => {
                self.is_on_wall = value
                    .as_bool()
                    .ok_or_else(|| "is_on_wall must be Bool".to_string())?;
                Ok(())
            }
            "is_on_ceiling" => {
                self.is_on_ceiling = value
                    .as_bool()
                    .ok_or_else(|| "is_on_ceiling must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for CharacterBody2D", name)),
        }
    }
}

impl Node for CharacterBody2D {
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

        let global_pos = ctx.my_global_position();
        match self.shape {
            Shape2D::Rect(rect) => {
                let world_rect = Rect2::new(global_pos + rect.position, rect.size);
                let screen_tl = canvas.world_to_screen(world_rect.position);
                let screen_size = world_rect.size * canvas.camera_zoom;
                canvas.draw_rect(
                    Rect2::new(screen_tl, screen_size),
                    Color::GREEN,
                    false,
                );
            }
            Shape2D::Circle { radius } => {
                let screen_pos = canvas.world_to_screen(global_pos);
                canvas.draw_circle(
                    screen_pos,
                    radius * canvas.camera_zoom,
                    Color::GREEN,
                    false,
                );
            }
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
