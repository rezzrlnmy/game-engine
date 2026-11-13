use super::canvas::{Canvas, Color};
use std::fs::File;
use std::io::{self, Write};

pub struct TerminalRenderer {
    output_width: usize,
    output_height: usize,
    buf_str: String,
}

impl TerminalRenderer {
    pub fn new(output_width: usize, output_height: usize) -> Self {
        Self {
            output_width,
            output_height,
            buf_str: String::with_capacity(output_width * output_height * 20),
        }
    }

    /// Renders canvas to ANSI terminal using half-block characters (▀)
    /// Top pixel is foreground, bottom pixel is background
    pub fn render_to_terminal(&mut self, canvas: &Canvas) -> io::Result<()> {
        self.buf_str.clear();
        // Move cursor to top-left and hide cursor
        self.buf_str.push_str("\x1b[H\x1b[?25l");

        let step_x = (canvas.width as f32 / self.output_width as f32).max(1.0);
        let step_y = (canvas.height as f32 / (self.output_height * 2) as f32).max(1.0);

        for row in 0..self.output_height {
            let y_top = (row * 2) as f32 * step_y;
            let y_bottom = (row * 2 + 1) as f32 * step_y;

            for col in 0..self.output_width {
                let x = col as f32 * step_x;

                let c_top = canvas.get_pixel(x as i32, y_top as i32);
                let c_bottom = canvas.get_pixel(x as i32, y_bottom as i32);

                // ANSI 24-bit foreground (top) and background (bottom)
                self.buf_str.push_str(&format!(
                    "\x1b[38;2;{};{};{}m\x1b[48;2;{};{};{}m▀",
                    c_top.r, c_top.g, c_top.b, c_bottom.r, c_bottom.g, c_bottom.b
                ));
            }
            self.buf_str.push_str("\x1b[0m\n");
        }

        let mut stdout = io::stdout().lock();
        stdout.write_all(self.buf_str.as_bytes())?;
        stdout.flush()?;
        Ok(())
    }

    pub fn cleanup_terminal() {
        print!("\x1b[0m\x1b[?25h"); // reset colors and show cursor
        let _ = io::stdout().flush();
    }
}

pub fn save_as_ppm(canvas: &Canvas, path: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    writeln!(file, "P6\n{} {}\n255", canvas.width, canvas.height)?;
    let mut bytes = Vec::with_capacity(canvas.width * canvas.height * 3);
    for &pixel in &canvas.buffer {
        let color = Color::hex(pixel);
        bytes.push(color.r);
        bytes.push(color.g);
        bytes.push(color.b);
    }
    file.write_all(&bytes)?;
    Ok(())
}
