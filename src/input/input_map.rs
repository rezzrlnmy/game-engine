use super::key::{InputEvent, Key, MouseButton};
use crate::math::Vec2;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct InputMap {
    actions: HashMap<String, Vec<Key>>,
    pressed_keys: HashSet<Key>,
    just_pressed_keys: HashSet<Key>,
    just_released_keys: HashSet<Key>,
    pressed_mouse: HashSet<MouseButton>,
    just_pressed_mouse: HashSet<MouseButton>,
    just_released_mouse: HashSet<MouseButton>,
    mouse_position: Vec2,
    prev_mouse_position: Option<Vec2>,
    mouse_delta: Vec2,
}

impl Default for InputMap {
    fn default() -> Self {
        let mut map = Self {
            actions: HashMap::new(),
            pressed_keys: HashSet::new(),
            just_pressed_keys: HashSet::new(),
            just_released_keys: HashSet::new(),
            pressed_mouse: HashSet::new(),
            just_pressed_mouse: HashSet::new(),
            just_released_mouse: HashSet::new(),
            mouse_position: Vec2::ZERO,
            prev_mouse_position: None,
            mouse_delta: Vec2::ZERO,
        };

        // Default Godot-like UI actions
        map.add_action("ui_left");
        map.action_add_key("ui_left", Key::Left);
        map.action_add_key("ui_left", Key::KeyA);

        map.add_action("ui_right");
        map.action_add_key("ui_right", Key::Right);
        map.action_add_key("ui_right", Key::KeyD);

        map.add_action("ui_up");
        map.action_add_key("ui_up", Key::Up);
        map.action_add_key("ui_up", Key::KeyW);

        map.add_action("ui_down");
        map.action_add_key("ui_down", Key::Down);
        map.action_add_key("ui_down", Key::KeyS);

        map.add_action("ui_accept");
        map.action_add_key("ui_accept", Key::Space);
        map.action_add_key("ui_accept", Key::Enter);

        map.add_action("ui_cancel");
        map.action_add_key("ui_cancel", Key::Escape);

        map
    }
}

impl InputMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_action(&mut self, action: &str) {
        self.actions.entry(action.to_string()).or_default();
    }

    pub fn action_add_key(&mut self, action: &str, key: Key) {
        let keys = self.actions.entry(action.to_string()).or_default();
        if !keys.contains(&key) {
            keys.push(key);
        }
    }

    pub fn handle_event(&mut self, event: InputEvent) {
        match event {
            InputEvent::Key { key, pressed, .. } => {
                if pressed {
                    if !self.pressed_keys.contains(&key) {
                        self.just_pressed_keys.insert(key);
                    }
                    self.pressed_keys.insert(key);
                } else {
                    if self.pressed_keys.contains(&key) {
                        self.just_released_keys.insert(key);
                    }
                    self.pressed_keys.remove(&key);
                }
            }
            InputEvent::MouseButton { button, pressed } => {
                if pressed {
                    if !self.pressed_mouse.contains(&button) {
                        self.just_pressed_mouse.insert(button);
                    }
                    self.pressed_mouse.insert(button);
                } else {
                    if self.pressed_mouse.contains(&button) {
                        self.just_released_mouse.insert(button);
                    }
                    self.pressed_mouse.remove(&button);
                }
            }
            InputEvent::MouseMove { x, y } => {
                let new_pos = Vec2::new(x, y);
                if let Some(prev) = self.prev_mouse_position {
                    self.mouse_delta += new_pos - prev;
                }
                self.prev_mouse_position = Some(new_pos);
                self.mouse_position = new_pos;
            }
        }
    }

    /// Prepares for next frame, clearing one-shot flags
    pub fn end_frame(&mut self) {
        self.just_pressed_keys.clear();
        self.just_released_keys.clear();
        self.just_pressed_mouse.clear();
        self.just_released_mouse.clear();
        self.mouse_delta = Vec2::ZERO;
    }

    pub fn is_key_pressed(&self, key: Key) -> bool {
        self.pressed_keys.contains(&key)
    }

    pub fn is_key_just_pressed(&self, key: Key) -> bool {
        self.just_pressed_keys.contains(&key)
    }

    pub fn is_key_just_released(&self, key: Key) -> bool {
        self.just_released_keys.contains(&key)
    }

    pub fn is_action_pressed(&self, action: &str) -> bool {
        if let Some(keys) = self.actions.get(action) {
            keys.iter().any(|k| self.pressed_keys.contains(k))
        } else {
            false
        }
    }

    pub fn is_action_just_pressed(&self, action: &str) -> bool {
        if let Some(keys) = self.actions.get(action) {
            keys.iter().any(|k| self.just_pressed_keys.contains(k))
        } else {
            false
        }
    }

    pub fn is_action_just_released(&self, action: &str) -> bool {
        if let Some(keys) = self.actions.get(action) {
            keys.iter().any(|k| self.just_released_keys.contains(k))
        } else {
            false
        }
    }

    /// Godot-like get_axis: e.g. get_axis("ui_left", "ui_right") -> -1.0, 0.0, or +1.0
    pub fn get_axis(&self, negative_action: &str, positive_action: &str) -> f32 {
        let mut axis = 0.0;
        if self.is_action_pressed(negative_action) {
            axis -= 1.0;
        }
        if self.is_action_pressed(positive_action) {
            axis += 1.0;
        }
        axis
    }

    /// Godot-like get_vector
    pub fn get_vector(
        &self,
        neg_x: &str,
        pos_x: &str,
        neg_y: &str,
        pos_y: &str,
    ) -> Vec2 {
        let x = self.get_axis(neg_x, pos_x);
        let y = self.get_axis(neg_y, pos_y);
        let vec = Vec2::new(x, y);
        if vec.length_squared() > 1.0 {
            vec.normalized()
        } else {
            vec
        }
    }

    pub fn get_mouse_position(&self) -> Vec2 {
        self.mouse_position
    }

    pub fn get_mouse_delta(&self) -> Vec2 {
        self.mouse_delta
    }

    pub fn is_mouse_button_pressed(&self, button: MouseButton) -> bool {
        self.pressed_mouse.contains(&button)
    }

    pub fn is_mouse_button_just_pressed(&self, button: MouseButton) -> bool {
        self.just_pressed_mouse.contains(&button)
    }

    pub fn is_mouse_button_just_released(&self, button: MouseButton) -> bool {
        self.just_released_mouse.contains(&button)
    }
}
