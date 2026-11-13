use crate::math::Vec2;
use crate::physics::Shape2D;
use crate::render::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropType {
    Float,
    Int,
    String,
    Bool,
    Vec2,
    Color,
    Shape,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropValue {
    Float(f32),
    Int(i64),
    String(String),
    Bool(bool),
    Vec2(Vec2),
    Color(Color),
    Shape(Shape2D),
}

impl PropValue {
    pub fn prop_type(&self) -> PropType {
        match self {
            PropValue::Float(_) => PropType::Float,
            PropValue::Int(_) => PropType::Int,
            PropValue::String(_) => PropType::String,
            PropValue::Bool(_) => PropType::Bool,
            PropValue::Vec2(_) => PropType::Vec2,
            PropValue::Color(_) => PropType::Color,
            PropValue::Shape(_) => PropType::Shape,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match self {
            PropValue::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            PropValue::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_string(&self) -> Option<&str> {
        match self {
            PropValue::String(v) => Some(v.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PropValue::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_vec2(&self) -> Option<Vec2> {
        match self {
            PropValue::Vec2(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<Color> {
        match self {
            PropValue::Color(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_shape(&self) -> Option<Shape2D> {
        match self {
            PropValue::Shape(v) => Some(*v),
            _ => None,
        }
    }
}

pub trait ReflectNode {
    fn class_name(&self) -> &str;
    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)>;
    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String>;

    fn get_property(&self, name: &str) -> Option<PropValue> {
        for (prop_name, _, val) in self.get_properties() {
            if prop_name == name {
                return Some(val);
            }
        }
        None
    }
}
