use crate::math::Rect2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Shape2D {
    Rect(Rect2),
    Circle { radius: f32 },
}

impl Default for Shape2D {
    fn default() -> Self {
        Shape2D::Rect(Rect2::from_xywh(-16.0, -16.0, 32.0, 32.0))
    }
}
