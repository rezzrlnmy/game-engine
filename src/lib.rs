pub mod core;
pub mod input;
pub mod math;
pub mod nodes;
pub mod physics;
pub mod render;
pub mod scene;

pub mod prelude {
    pub use crate::core::{App, ConnectionId, EngineMode, SignalArg, SignalBus, Time};
    pub use crate::input::{InputEvent, InputMap, Key, MouseButton};
    pub use crate::math::{Rect2, Transform2D, Vec2};
    pub use crate::nodes::{Area2D, Camera2D, CharacterBody2D, Label, Node2D, Sprite2D, Timer};
    pub use crate::physics::{check_collision, CollisionInfo, Shape2D};
    pub use crate::render::{save_as_ppm, Canvas, Color, TerminalRenderer, Texture, WindowManager};
    pub use crate::scene::{
        Node, NodeContext, NodeEntry, NodeId, NodePath, NodeRegistry, PropType, PropValue,
        ReflectNode, SceneSerializer, SceneTree,
    };
}
