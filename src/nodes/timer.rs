use crate::core::SignalArg;
use crate::scene::{Node, NodeContext, PropType, PropValue, ReflectNode};
use std::any::Any;

pub struct Timer {
    name: String,
    pub wait_time: f32,
    pub one_shot: bool,
    pub autostart: bool,
    time_left: f32,
    is_running: bool,
}

impl Timer {
    pub fn new(name: &str, wait_time: f32) -> Self {
        Self {
            name: name.to_string(),
            wait_time,
            one_shot: false,
            autostart: true,
            time_left: wait_time,
            is_running: false,
        }
    }

    pub fn start(&mut self, time: Option<f32>) {
        if let Some(t) = time {
            self.wait_time = t;
        }
        self.time_left = self.wait_time;
        self.is_running = true;
    }

    pub fn stop(&mut self) {
        self.is_running = false;
    }

    pub fn is_stopped(&self) -> bool {
        !self.is_running
    }

    pub fn is_running(&self) -> bool {
        self.is_running
    }

    pub fn time_left(&self) -> f32 {
        self.time_left
    }
}

impl ReflectNode for Timer {
    fn class_name(&self) -> &str {
        "Timer"
    }

    fn get_properties(&self) -> Vec<(&'static str, PropType, PropValue)> {
        vec![
            (
                "wait_time",
                PropType::Float,
                PropValue::Float(self.wait_time),
            ),
            ("one_shot", PropType::Bool, PropValue::Bool(self.one_shot)),
            ("autostart", PropType::Bool, PropValue::Bool(self.autostart)),
            (
                "time_left",
                PropType::Float,
                PropValue::Float(self.time_left),
            ),
            (
                "is_running",
                PropType::Bool,
                PropValue::Bool(self.is_running),
            ),
        ]
    }

    fn set_property(&mut self, name: &str, value: PropValue) -> Result<(), String> {
        match name {
            "wait_time" => {
                self.wait_time = value
                    .as_float()
                    .ok_or_else(|| "wait_time must be Float".to_string())?;
                Ok(())
            }
            "one_shot" => {
                self.one_shot = value
                    .as_bool()
                    .ok_or_else(|| "one_shot must be Bool".to_string())?;
                Ok(())
            }
            "autostart" => {
                self.autostart = value
                    .as_bool()
                    .ok_or_else(|| "autostart must be Bool".to_string())?;
                Ok(())
            }
            "time_left" => {
                self.time_left = value
                    .as_float()
                    .ok_or_else(|| "time_left must be Float".to_string())?;
                Ok(())
            }
            "is_running" => {
                self.is_running = value
                    .as_bool()
                    .ok_or_else(|| "is_running must be Bool".to_string())?;
                Ok(())
            }
            _ => Err(format!("Unknown property '{}' for Timer", name)),
        }
    }
}

impl Node for Timer {
    fn name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    fn ready(&mut self, _ctx: &mut NodeContext) {
        if self.autostart {
            self.start(None);
        }
    }

    fn process(&mut self, ctx: &mut NodeContext, delta: f32) {
        if !self.is_running {
            return;
        }

        self.time_left -= delta;
        if self.time_left <= 0.0 {
            let my_id = ctx.current_id.0 as i64;
            ctx.emit_signal("timeout", &[SignalArg::Int(my_id)]);

            if self.one_shot {
                self.is_running = false;
                self.time_left = 0.0;
            } else {
                self.time_left += self.wait_time;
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
