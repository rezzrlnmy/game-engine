use super::Color;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>, // 0xAARRGGBB
}

impl Texture {
    pub fn new(width: usize, height: usize, pixels: Vec<u32>) -> Self {
        assert_eq!(
            width * height,
            pixels.len(),
            "Texture pixel length mismatch: {}x{} != {}",
            width,
            height,
            pixels.len()
        );
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn from_color(width: usize, height: usize, color: Color) -> Self {
        let val = ((color.a as u32) << 24)
            | ((color.r as u32) << 16)
            | ((color.g as u32) << 8)
            | (color.b as u32);
        Self {
            width,
            height,
            pixels: vec![val; width * height],
        }
    }

    pub fn from_png_bytes(bytes: &[u8]) -> Result<Self, String> {
        let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|e| format!("Failed to decode PNG: {}", e))?;
        let rgba = img.to_rgba8();
        let width = rgba.width() as usize;
        let height = rgba.height() as usize;
        let mut pixels = Vec::with_capacity(width * height);
        for pixel in rgba.pixels() {
            let r = pixel[0] as u32;
            let g = pixel[1] as u32;
            let b = pixel[2] as u32;
            let a = pixel[3] as u32;
            pixels.push((a << 24) | (r << 16) | (g << 8) | b);
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn to_png_bytes(&self) -> Result<Vec<u8>, String> {
        let mut rgba = Vec::with_capacity(self.width * self.height * 4);
        for &p in &self.pixels {
            let a = ((p >> 24) & 0xFF) as u8;
            let r = ((p >> 16) & 0xFF) as u8;
            let g = ((p >> 8) & 0xFF) as u8;
            let b = (p & 0xFF) as u8;
            rgba.push(r);
            rgba.push(g);
            rgba.push(b);
            rgba.push(a);
        }
        let img_buf: image::RgbaImage =
            image::ImageBuffer::from_raw(self.width as u32, self.height as u32, rgba)
                .ok_or_else(|| "Failed to create image buffer".to_string())?;

        let mut bytes = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut bytes);
        img_buf
            .write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|e| format!("Failed to encode PNG: {}", e))?;
        Ok(bytes)
    }

    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let bytes = std::fs::read(path.as_ref())
            .map_err(|e| format!("Failed to read file '{}': {}", path.as_ref().display(), e))?;
        Self::from_png_bytes(&bytes)
    }

    #[inline]
    pub fn get_pixel(&self, x: usize, y: usize) -> Color {
        if x < self.width && y < self.height {
            let p = self.pixels[y * self.width + x];
            Color {
                a: ((p >> 24) & 0xFF) as u8,
                r: ((p >> 16) & 0xFF) as u8,
                g: ((p >> 8) & 0xFF) as u8,
                b: (p & 0xFF) as u8,
            }
        } else {
            Color::TRANSPARENT
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: usize, y: usize, color: Color) {
        if x < self.width && y < self.height {
            let val = ((color.a as u32) << 24)
                | ((color.r as u32) << 16)
                | ((color.g as u32) << 8)
                | (color.b as u32);
            self.pixels[y * self.width + x] = val;
        }
    }
}
