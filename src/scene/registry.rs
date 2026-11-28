use crate::math::Vec2;
use crate::nodes::{
    Area2D, Area3D, Camera2D, Camera3D, CharacterBody2D, CharacterBody3D, Collider3D,
    DirectionalLight3D, Label, MeshInstance3D, Node2D, Node3D, PointLight3D, Sprite2D, Timer,
    Water3D,
};
use crate::physics::{Shape2D, Shape3D};
use crate::render::Color;
use crate::scene::node::Node;
use std::collections::HashMap;

pub type NodeConstructor = fn(name: &str) -> Box<dyn Node>;

pub struct NodeRegistry {
    factories: HashMap<String, NodeConstructor>,
}

impl Default for NodeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl NodeRegistry {
    pub fn new() -> Self {
        let mut reg = Self {
            factories: HashMap::new(),
        };
        // 2D nodes
        reg.register("Node2D", |name| Box::new(Node2D::new(name)));
        reg.register("Sprite2D", |name| {
            Box::new(Sprite2D::new(name, Vec2::new(32.0, 32.0), Color::WHITE))
        });
        reg.register("Camera2D", |name| Box::new(Camera2D::new(name)));
        reg.register("Area2D", |name| {
            Box::new(Area2D::new(name, Shape2D::default()))
        });
        reg.register("CharacterBody2D", |name| {
            Box::new(CharacterBody2D::new(name, Shape2D::default()))
        });
        reg.register("Label", |name| Box::new(Label::new(name, "")));
        reg.register("Timer", |name| Box::new(Timer::new(name, 1.0)));

        // 3D nodes
        reg.register("Node3D", |name| Box::new(Node3D::new(name)));
        reg.register("MeshInstance3D", |name| {
            Box::new(MeshInstance3D::new(name, "cube", Color::rgb(120, 175, 235)))
        });
        reg.register("Camera3D", |name| Box::new(Camera3D::new(name)));
        reg.register("DirectionalLight3D", |name| {
            Box::new(DirectionalLight3D::new(name))
        });
        reg.register("PointLight3D", |name| Box::new(PointLight3D::new(name)));
        reg.register("CharacterBody3D", |name| {
            Box::new(CharacterBody3D::new(name, Shape3D::default()))
        });
        reg.register("Collider3D", |name| {
            Box::new(Collider3D::new(name, Shape3D::default()))
        });
        reg.register("Area3D", |name| {
            Box::new(Area3D::new(name, Shape3D::default()))
        });
        reg.register("Water3D", |name| {
            Box::new(Water3D::new(name, crate::math::Vec3::new(10.0, 1.5, 10.0)))
        });
        reg
    }

    pub fn register(&mut self, class_name: &str, constructor: NodeConstructor) {
        self.factories.insert(class_name.to_string(), constructor);
    }

    pub fn create(&self, class_name: &str, name: &str) -> Option<Box<dyn Node>> {
        self.factories.get(class_name).map(|f| f(name))
    }

    pub fn contains(&self, class_name: &str) -> bool {
        self.factories.contains_key(class_name)
    }

    pub fn registered_classes(&self) -> Vec<String> {
        let mut classes: Vec<_> = self.factories.keys().cloned().collect();
        classes.sort();
        classes
    }
}
