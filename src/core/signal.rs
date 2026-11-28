use crate::math::{Vec2, Vec3};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum SignalArg {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Vec2(Vec2),
    Vec3(Vec3),
}

impl From<bool> for SignalArg {
    fn from(v: bool) -> Self {
        SignalArg::Bool(v)
    }
}

impl From<i64> for SignalArg {
    fn from(v: i64) -> Self {
        SignalArg::Int(v)
    }
}

impl From<i32> for SignalArg {
    fn from(v: i32) -> Self {
        SignalArg::Int(v as i64)
    }
}

impl From<f32> for SignalArg {
    fn from(v: f32) -> Self {
        SignalArg::Float(v as f64)
    }
}

impl From<f64> for SignalArg {
    fn from(v: f64) -> Self {
        SignalArg::Float(v)
    }
}

impl From<String> for SignalArg {
    fn from(v: String) -> Self {
        SignalArg::String(v)
    }
}

impl From<&str> for SignalArg {
    fn from(v: &str) -> Self {
        SignalArg::String(v.to_string())
    }
}

impl From<Vec2> for SignalArg {
    fn from(v: Vec2) -> Self {
        SignalArg::Vec2(v)
    }
}

impl From<Vec3> for SignalArg {
    fn from(v: Vec3) -> Self {
        SignalArg::Vec3(v)
    }
}

pub type SignalCallback = Box<dyn FnMut(&[SignalArg])>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionId(pub u64);

pub struct SignalBus {
    next_id: u64,
    // signal_name -> list of (id, callback)
    callbacks: HashMap<String, Vec<(ConnectionId, Rc<RefCell<SignalCallback>>)>>,
    // queued signals for deferred emission (Godot call_deferred / emit_signal)
    queue: Vec<(String, Vec<SignalArg>)>,
}

impl Default for SignalBus {
    fn default() -> Self {
        Self {
            next_id: 1,
            callbacks: HashMap::new(),
            queue: Vec::new(),
        }
    }
}

impl SignalBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connect<F>(&mut self, signal_name: &str, callback: F) -> ConnectionId
    where
        F: FnMut(&[SignalArg]) + 'static,
    {
        let id = ConnectionId(self.next_id);
        self.next_id += 1;

        let entry = self.callbacks.entry(signal_name.to_string()).or_default();
        entry.push((id, Rc::new(RefCell::new(Box::new(callback)))));
        id
    }

    pub fn disconnect(&mut self, signal_name: &str, connection_id: ConnectionId) -> bool {
        if let Some(listeners) = self.callbacks.get_mut(signal_name) {
            let initial_len = listeners.len();
            listeners.retain(|(id, _)| *id != connection_id);
            listeners.len() < initial_len
        } else {
            false
        }
    }

    pub fn emit(&mut self, signal_name: &str, args: &[SignalArg]) {
        if let Some(listeners) = self.callbacks.get(signal_name) {
            let listeners_clone = listeners.clone();
            for (_, cb) in listeners_clone {
                (cb.borrow_mut())(args);
            }
        }
    }

    pub fn emit_deferred(&mut self, signal_name: &str, args: Vec<SignalArg>) {
        self.queue.push((signal_name.to_string(), args));
    }

    pub fn flush_deferred(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let pending = std::mem::take(&mut self.queue);
        for (signal_name, args) in pending {
            self.emit(&signal_name, &args);
        }
    }
}
