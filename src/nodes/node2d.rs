use crate::scene::{Node, PropType, PropValue, ReflectNode};
use std::any::Any;

pub struct Node2D {
    name: String,
}

impl Node2D {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
        }
    }
}

impl ReflectNode for Node2D {
    fn class_name(&self) -> &str {
        "Node2D"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        Vec::new()
    }

    fn set_property(&mut self, name: &str, _value: PropValue) -> Result<(), String> {
        Err(format!("Unknown property '{}' for Node2D", name))
    }
}

impl Node for Node2D {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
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
