use crate::core::SignalArg;
use crate::scene::{Node, NodeContext};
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

    pub fn time_left(&self) -> f32 {
        self.time_left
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
}
