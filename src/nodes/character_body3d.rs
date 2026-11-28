use crate::math::Vec3;
use crate::physics::{check_collision_3d, Shape3D};
use crate::render::{Canvas, Color};
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

/// 3D kinematic character controller with `move_and_slide_3d`.
pub struct CharacterBody3D {
    name: String,
    pub velocity: Vec3,
    pub shape: Shape3D,
    pub is_on_floor: bool,
    pub is_on_wall: bool,
    pub is_on_ceiling: bool,
    pub step_height: f32,
    pub debug_draw: bool,
}

impl CharacterBody3D {
    pub fn new(name: &str, shape: Shape3D) -> Self {
        Self {
            name: name.to_string(),
            velocity: Vec3::ZERO,
            shape,
            is_on_floor: false,
            is_on_wall: false,
            is_on_ceiling: false,
            step_height: 0.35,
            debug_draw: false,
        }
    }

    /// Moves the body using `velocity` and slides along colliding 3D shapes.
    pub fn move_and_slide_3d(&mut self, ctx: &mut NodeContext, obstacles: &[(Vec3, Shape3D)]) {
        let dt = ctx.physics_delta();
        let cur_pos = ctx.my_position_3d();
        let new_pos = self.step_move_and_slide(cur_pos, dt, obstacles);
        ctx.set_my_position_3d(new_pos);
    }

    /// Pure position solver useful both inside `NodeContext` and standalone character controllers.
    pub fn step_move_and_slide(
        &mut self,
        start_pos: Vec3,
        dt: f32,
        obstacles: &[(Vec3, Shape3D)],
    ) -> Vec3 {
        let mut cur_pos = start_pos;
        self.is_on_floor = false;
        self.is_on_wall = false;
        self.is_on_ceiling = false;

        let steps = 4;
        let step_dt = dt / steps as f32;

        for _ in 0..steps {
            cur_pos += self.velocity * step_dt;

            for (obs_pos, obs_shape) in obstacles {
                if let Some(col) = check_collision_3d(cur_pos, &self.shape, *obs_pos, obs_shape) {
                    cur_pos += col.normal * col.depth;

                    let normal_vel = self.velocity.dot(col.normal);
                    if normal_vel < 0.0 {
                        self.velocity -= col.normal * normal_vel;
                    }

                    if col.normal.y > 0.6 {
                        self.is_on_floor = true;
                    } else if col.normal.y < -0.6 {
                        self.is_on_ceiling = true;
                    }
                    if col.normal.x.abs() > 0.5 || col.normal.z.abs() > 0.5 {
                        self.is_on_wall = true;
                    }
                }
            }
        }

        cur_pos
    }
}

impl ReflectNode for CharacterBody3D {
    fn class_name(&self) -> &str {
        "CharacterBody3D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            ("velocity", PropType::Vec3, PropValue::Vec3(self.velocity)),
            ("shape", PropType::Shape3D, PropValue::Shape3D(self.shape)),
            (
                "step_height",
                PropType::Float,
                PropValue::Float(self.step_height),
            ),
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
                    .as_vec3()
                    .ok_or_else(|| "velocity must be Vec3".to_string())?;
                Ok(())
            }
            "shape" => {
                self.shape = value
                    .as_shape_3d()
                    .ok_or_else(|| "shape must be Shape3D".to_string())?;
                Ok(())
            }
            "step_height" => {
                self.step_height = value
                    .as_float()
                    .ok_or_else(|| "step_height must be Float".to_string())?
                    .max(0.0);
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
            _ => Err(format!("Unknown property '{}' for CharacterBody3D", name)),
        }
    }
}

impl Node for CharacterBody3D {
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
        draw_aabb_wireframe(canvas, aabb.min, aabb.max, Color::CYAN);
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

pub(crate) fn draw_aabb_wireframe(canvas: &mut Canvas, min: Vec3, max: Vec3, color: Color) {
    let corners = [
        Vec3::new(min.x, min.y, min.z),
        Vec3::new(max.x, min.y, min.z),
        Vec3::new(max.x, max.y, min.z),
        Vec3::new(min.x, max.y, min.z),
        Vec3::new(min.x, min.y, max.z),
        Vec3::new(max.x, min.y, max.z),
        Vec3::new(max.x, max.y, max.z),
        Vec3::new(min.x, max.y, max.z),
    ];
    let edges = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (a, b) in edges {
        canvas.draw_line_3d(corners[a], corners[b], color, true);
    }
}
