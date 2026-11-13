use crate::core::SignalArg;
use crate::math::Rect2;
use crate::physics::Shape2D;
use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext, NodeId};
use std::any::Any;
use std::collections::HashSet;

pub struct Area2D {
    name: String,
    pub shape: Shape2D,
    pub debug_draw: bool,
    pub debug_color: Color,
    overlapping_bodies: HashSet<NodeId>,
}

impl Area2D {
    pub fn new(name: &str, shape: Shape2D) -> Self {
        Self {
            name: name.to_string(),
            shape,
            debug_draw: false,
            debug_color: Color::rgba(255, 230, 0, 100),
            overlapping_bodies: HashSet::new(),
        }
    }

    pub fn is_overlapping(&self, id: NodeId) -> bool {
        self.overlapping_bodies.contains(&id)
    }

    pub fn set_overlapping(&mut self, ctx: &mut NodeContext, id: NodeId, overlapping: bool) {
        if overlapping {
            if self.overlapping_bodies.insert(id) {
                let my_id = ctx.current_id.0 as i64;
                let target_id = id.0 as i64;
                ctx.emit_signal(
                    "body_entered",
                    &[SignalArg::Int(my_id), SignalArg::Int(target_id)],
                );
            }
        } else {
            if self.overlapping_bodies.remove(&id) {
                let my_id = ctx.current_id.0 as i64;
                let target_id = id.0 as i64;
                ctx.emit_signal(
                    "body_exited",
                    &[SignalArg::Int(my_id), SignalArg::Int(target_id)],
                );
            }
        }
    }
}

impl Node for Area2D {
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
                    self.debug_color,
                    false,
                );
            }
            Shape2D::Circle { radius } => {
                let screen_pos = canvas.world_to_screen(global_pos);
                canvas.draw_circle(
                    screen_pos,
                    radius * canvas.camera_zoom,
                    self.debug_color,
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
}
