pub mod canvas;
pub mod font;
pub mod terminal;
pub mod window;

pub use canvas::{Canvas, Color};
pub use terminal::{save_as_ppm, TerminalRenderer};
pub use window::WindowManager;
