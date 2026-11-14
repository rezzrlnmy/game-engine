use crate::input::InputEvent;
#[cfg(feature = "window")]
use crate::input::{Key, MouseButton};
use crate::render::canvas::Canvas;

#[cfg(feature = "window")]
use minifb::{Window, WindowOptions};

pub struct WindowManager {
    #[cfg(feature = "window")]
    window: Option<Window>,
    #[allow(dead_code)]
    title: String,
    #[allow(dead_code)]
    width: usize,
    #[allow(dead_code)]
    height: usize,
}

impl WindowManager {
    pub fn new(title: &str, width: usize, height: usize) -> Self {
        Self {
            #[cfg(feature = "window")]
            window: None,
            title: title.to_string(),
            width,
            height,
        }
    }

    pub fn init(&mut self) -> Result<(), String> {
        #[cfg(feature = "window")]
        {
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                // Prevent X11/XWayland segfault when XMODIFIERS is @im=ibus without active X11 ibus bridge
                if let Ok(xmod) = std::env::var("XMODIFIERS") {
                    if xmod.contains("ibus") {
                        std::env::set_var("XMODIFIERS", "@im=none");
                    }
                }
            }

            let opts = WindowOptions {
                resize: true,
                scale: minifb::Scale::X1,
                ..WindowOptions::default()
            };
            let mut win = Window::new(&self.title, self.width, self.height, opts)
                .map_err(|e| format!("Failed to create Linux native window: {}", e))?;
            win.set_target_fps(60);
            self.window = Some(win);
            Ok(())
        }
        #[cfg(not(feature = "window"))]
        {
            Err("Window feature not enabled".to_string())
        }
    }

    pub fn is_open(&self) -> bool {
        #[cfg(feature = "window")]
        {
            self.window.as_ref().map(|w| w.is_open()).unwrap_or(false)
        }
        #[cfg(not(feature = "window"))]
        {
            false
        }
    }

    pub fn present(&mut self, canvas: &Canvas) -> Result<(), String> {
        #[cfg(feature = "window")]
        {
            if let Some(win) = self.window.as_mut() {
                win.update_with_buffer(&canvas.buffer, canvas.width, canvas.height)
                    .map_err(|e| format!("Window buffer update error: {}", e))?;
                Ok(())
            } else {
                Err("Window not initialized".to_string())
            }
        }
        #[cfg(not(feature = "window"))]
        {
            let _ = canvas;
            Ok(())
        }
    }

    pub fn poll_events(&mut self) -> Vec<InputEvent> {
        #[allow(unused_mut)]
        let mut events = Vec::new();
        #[cfg(feature = "window")]
        {
            if let Some(win) = self.window.as_ref() {
                // Poll keys
                for key in win.get_keys() {
                    if let Some(k) = map_minifb_key(key) {
                        events.push(InputEvent::Key {
                            key: k,
                            pressed: true,
                            repeat: false,
                        });
                    }
                }

                // Poll mouse position
                if let Some((mx, my)) = win.get_mouse_pos(minifb::MouseMode::Pass) {
                    events.push(InputEvent::MouseMove { x: mx, y: my });
                }

                // Poll mouse buttons
                if win.get_mouse_down(minifb::MouseButton::Left) {
                    events.push(InputEvent::MouseButton {
                        button: MouseButton::Left,
                        pressed: true,
                    });
                }
                if win.get_mouse_down(minifb::MouseButton::Right) {
                    events.push(InputEvent::MouseButton {
                        button: MouseButton::Right,
                        pressed: true,
                    });
                }
            }
        }
        events
    }
}

#[cfg(feature = "window")]
fn map_minifb_key(key: minifb::Key) -> Option<Key> {
    match key {
        minifb::Key::A => Some(Key::KeyA),
        minifb::Key::B => Some(Key::KeyB),
        minifb::Key::C => Some(Key::KeyC),
        minifb::Key::D => Some(Key::KeyD),
        minifb::Key::E => Some(Key::KeyE),
        minifb::Key::F => Some(Key::KeyF),
        minifb::Key::G => Some(Key::KeyG),
        minifb::Key::H => Some(Key::KeyH),
        minifb::Key::I => Some(Key::KeyI),
        minifb::Key::J => Some(Key::KeyJ),
        minifb::Key::K => Some(Key::KeyK),
        minifb::Key::L => Some(Key::KeyL),
        minifb::Key::M => Some(Key::KeyM),
        minifb::Key::N => Some(Key::KeyN),
        minifb::Key::O => Some(Key::KeyO),
        minifb::Key::P => Some(Key::KeyP),
        minifb::Key::Q => Some(Key::KeyQ),
        minifb::Key::R => Some(Key::KeyR),
        minifb::Key::S => Some(Key::KeyS),
        minifb::Key::T => Some(Key::KeyT),
        minifb::Key::U => Some(Key::KeyU),
        minifb::Key::V => Some(Key::KeyV),
        minifb::Key::W => Some(Key::KeyW),
        minifb::Key::X => Some(Key::KeyX),
        minifb::Key::Y => Some(Key::KeyY),
        minifb::Key::Z => Some(Key::KeyZ),
        minifb::Key::Key0 => Some(Key::Num0),
        minifb::Key::Key1 => Some(Key::Num1),
        minifb::Key::Key2 => Some(Key::Num2),
        minifb::Key::Key3 => Some(Key::Num3),
        minifb::Key::Key4 => Some(Key::Num4),
        minifb::Key::Key5 => Some(Key::Num5),
        minifb::Key::Key6 => Some(Key::Num6),
        minifb::Key::Key7 => Some(Key::Num7),
        minifb::Key::Key8 => Some(Key::Num8),
        minifb::Key::Key9 => Some(Key::Num9),
        minifb::Key::Space => Some(Key::Space),
        minifb::Key::Enter => Some(Key::Enter),
        minifb::Key::Escape => Some(Key::Escape),
        minifb::Key::Left => Some(Key::Left),
        minifb::Key::Right => Some(Key::Right),
        minifb::Key::Up => Some(Key::Up),
        minifb::Key::Down => Some(Key::Down),
        minifb::Key::LeftShift => Some(Key::LeftShift),
        minifb::Key::RightShift => Some(Key::RightShift),
        minifb::Key::LeftCtrl => Some(Key::LeftControl),
        minifb::Key::RightCtrl => Some(Key::RightControl),
        minifb::Key::Tab => Some(Key::Tab),
        minifb::Key::Backspace => Some(Key::Backspace),
        _ => None,
    }
}
