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

    #[inline]
    pub fn sample_wrapped(&self, u: f32, v: f32) -> Color {
        let p = self.sample_wrapped_u32(u, v);
        Color {
            a: ((p >> 24) & 0xFF) as u8,
            r: ((p >> 16) & 0xFF) as u8,
            g: ((p >> 8) & 0xFF) as u8,
            b: (p & 0xFF) as u8,
        }
    }

    #[inline]
    pub fn sample_wrapped_u32(&self, u: f32, v: f32) -> u32 {
        if self.width == 0 || self.height == 0 {
            return 0xFFFFFFFF;
        }
        let x = if self.width.is_power_of_two() {
            ((u * self.width as f32).floor() as i32 as isize as usize) & (self.width - 1)
        } else {
            ((u.rem_euclid(1.0) * self.width as f32) as usize).min(self.width - 1)
        };
        let y = if self.height.is_power_of_two() {
            ((v * self.height as f32).floor() as i32 as isize as usize) & (self.height - 1)
        } else {
            ((v.rem_euclid(1.0) * self.height as f32) as usize).min(self.height - 1)
        };
        self.pixels[y * self.width + x]
    }

    #[inline]
    pub fn sample_bilinear(&self, u: f32, v: f32) -> Color {
        if self.width == 0 || self.height == 0 {
            return Color::WHITE;
        }
        let fx = u.rem_euclid(1.0) * self.width as f32 - 0.5;
        let fy = v.rem_euclid(1.0) * self.height as f32 - 0.5;
        let x0 = (fx.floor() as isize).rem_euclid(self.width as isize) as usize;
        let y0 = (fy.floor() as isize).rem_euclid(self.height as isize) as usize;
        let x1 = (x0 + 1) % self.width;
        let y1 = (y0 + 1) % self.height;
        let tx = fx - fx.floor();
        let ty = fy - fy.floor();

        let c00 = self.get_pixel(x0, y0);
        let c10 = self.get_pixel(x1, y0);
        let c01 = self.get_pixel(x0, y1);
        let c11 = self.get_pixel(x1, y1);

        let lerp = |a: u8, b: u8, t: f32| a as f32 + (b as f32 - a as f32) * t;
        let r0 = lerp(c00.r, c10.r, tx);
        let g0 = lerp(c00.g, c10.g, tx);
        let b0 = lerp(c00.b, c10.b, tx);
        let r1 = lerp(c01.r, c11.r, tx);
        let g1 = lerp(c01.g, c11.g, tx);
        let b1 = lerp(c01.b, c11.b, tx);

        Color::rgb(
            (r0 + (r1 - r0) * ty) as u8,
            (g0 + (g1 - g0) * ty) as u8,
            (b0 + (b1 - b0) * ty) as u8,
        )
    }

    pub fn from_procedural(spec: &str) -> Option<Self> {
        match spec.trim().to_lowercase().as_str() {
            "proc:checker" | "proc:checkerboard" => Some(Self::checkerboard(
                128,
                16,
                Color::rgb(215, 220, 230),
                Color::rgb(65, 72, 88),
            )),
            "proc:stone" | "proc:stone_brick" => Some(Self::stone_brick(128)),
            "proc:crate" | "proc:wood" => Some(Self::crate_wood(128)),
            "proc:moss" | "proc:mossy_floor" => Some(Self::mossy_floor(128)),
            "proc:lava" => Some(Self::lava_glow(128)),
            "proc:crystal" => Some(Self::crystal_facets(128, Color::rgb(70, 220, 255))),
            "proc:water" => Some(Self::water_caustics(128)),
            _ => None,
        }
    }

    pub fn checkerboard(size: usize, tile_px: usize, c1: Color, c2: Color) -> Self {
        let size = size.max(4);
        let tile = tile_px.max(1);
        let mut tex = Self::from_color(size, size, c1);
        for y in 0..size {
            for x in 0..size {
                if ((x / tile) + (y / tile)) % 2 == 1 {
                    tex.set_pixel(x, y, c2);
                }
            }
        }
        tex
    }

    pub fn stone_brick(size: usize) -> Self {
        let size = size.max(16);
        let mut tex = Self::from_color(size, size, Color::rgb(112, 118, 128));
        let brick_h = (size / 4).max(4);
        let brick_w = (size / 2).max(6);
        for y in 0..size {
            let row = y / brick_h;
            let local_y = y % brick_h;
            let offset_x = if row % 2 == 1 { brick_w / 2 } else { 0 };
            for x in 0..size {
                let local_x = (x + offset_x) % brick_w;
                let noise = hash_u8(x, y) as i16 % 18 - 9;
                if local_y == 0 || local_x == 0 {
                    let m = (56 + noise / 2).clamp(30, 90) as u8;
                    tex.set_pixel(x, y, Color::rgb(m, m + 2, m + 6));
                } else {
                    let shade = if local_y == 1 || local_x == 1 { 14 } else { 0 };
                    let r = (108 + noise + shade).clamp(40, 190) as u8;
                    let g = (114 + noise + shade).clamp(40, 195) as u8;
                    let b = (126 + noise + shade).clamp(45, 205) as u8;
                    tex.set_pixel(x, y, Color::rgb(r, g, b));
                }
            }
        }
        tex
    }

    pub fn crate_wood(size: usize) -> Self {
        let size = size.max(16);
        let mut tex = Self::from_color(size, size, Color::rgb(148, 102, 56));
        let border = (size / 8).max(2);
        for y in 0..size {
            for x in 0..size {
                let grain = (hash_u8(x / 3, y) % 16) as i16 - 8;
                let on_border = x < border || x >= size - border || y < border || y >= size - border;
                let diag = (x as i32 - y as i32).abs() <= (border as i32 / 2).max(1);
                let plank_seam = y % (size / 4).max(4) == 0;
                if on_border || diag {
                    let r = (118 + grain).clamp(50, 180) as u8;
                    let g = (76 + grain).clamp(35, 140) as u8;
                    let b = (40 + grain / 2).clamp(20, 90) as u8;
                    tex.set_pixel(x, y, Color::rgb(r, g, b));
                } else if plank_seam {
                    tex.set_pixel(x, y, Color::rgb(78, 48, 26));
                } else {
                    let r = (162 + grain).clamp(70, 210) as u8;
                    let g = (114 + grain).clamp(50, 170) as u8;
                    let b = (64 + grain / 2).clamp(25, 115) as u8;
                    tex.set_pixel(x, y, Color::rgb(r, g, b));
                }
            }
        }
        tex
    }

    pub fn mossy_floor(size: usize) -> Self {
        let size = size.max(16);
        let mut tex = Self::from_color(size, size, Color::rgb(74, 88, 76));
        let tile = (size / 4).max(4);
        for y in 0..size {
            for x in 0..size {
                let n = hash_u8(x, y);
                let seam = x % tile == 0 || y % tile == 0;
                if seam {
                    tex.set_pixel(x, y, Color::rgb(42, 56, 44));
                } else if n % 5 == 0 {
                    tex.set_pixel(
                        x,
                        y,
                        Color::rgb(58 + (n % 14), 108 + (n % 22), 64 + (n % 12)),
                    );
                } else {
                    let v = 78 + (n % 18);
                    tex.set_pixel(x, y, Color::rgb(v, v + 6, v + 4));
                }
            }
        }
        tex
    }

    pub fn lava_glow(size: usize) -> Self {
        let size = size.max(16);
        let mut tex = Self::from_color(size, size, Color::rgb(52, 16, 12));
        for y in 0..size {
            for x in 0..size {
                let fx = x as f32 / size as f32 * std::f32::consts::TAU;
                let fy = y as f32 / size as f32 * std::f32::consts::TAU;
                let wave = ((fx * 2.0).sin() + (fy * 3.0).cos() + ((fx + fy) * 2.0).sin()) / 3.0;
                if wave > 0.35 {
                    tex.set_pixel(x, y, Color::rgb(255, 195, 50));
                } else if wave > 0.05 {
                    tex.set_pixel(x, y, Color::rgb(235, 95, 24));
                } else {
                    let n = hash_u8(x, y) % 16;
                    tex.set_pixel(x, y, Color::rgb(55 + n, 22 + n / 2, 18));
                }
            }
        }
        tex
    }

    pub fn crystal_facets(size: usize, base_color: Color) -> Self {
        let size = size.max(16);
        let mut tex = Self::from_color(size, size, base_color);
        for y in 0..size {
            for x in 0..size {
                let facet = ((x / 8) ^ (y / 8)) % 4;
                let mult = match facet {
                    0 => 0.78,
                    1 => 0.95,
                    2 => 1.12,
                    _ => 1.28,
                };
                let edge = x % 8 == 0 || y % 8 == 0;
                let m = if edge { 1.35 } else { mult };
                let r = (base_color.r as f32 * m).clamp(0.0, 255.0) as u8;
                let g = (base_color.g as f32 * m).clamp(0.0, 255.0) as u8;
                let b = (base_color.b as f32 * m).clamp(0.0, 255.0) as u8;
                tex.set_pixel(x, y, Color::rgb(r, g, b));
            }
        }
        tex
    }

    pub fn water_caustics(size: usize) -> Self {
        let size = size.max(16);
        let mut tex = Self::from_color(size, size, Color::rgb(24, 118, 168));
        for y in 0..size {
            for x in 0..size {
                let fx = x as f32 / size as f32 * std::f32::consts::TAU;
                let fy = y as f32 / size as f32 * std::f32::consts::TAU;
                let v1 = (fx * 2.0 + (fy * 3.0).sin()).sin();
                let v2 = (fy * 2.0 - (fx * 2.0).cos()).cos();
                let caustic = ((v1 * v2).abs()).powf(1.8);
                let n = (hash_u8(x, y) % 10) as f32;
                let r = (22.0 + caustic * 115.0 + n * 0.4).clamp(0.0, 255.0) as u8;
                let g = (112.0 + caustic * 120.0 + n * 0.6).clamp(0.0, 255.0) as u8;
                let b = (165.0 + caustic * 85.0 + n * 0.5).clamp(0.0, 255.0) as u8;
                tex.set_pixel(x, y, Color::rgb(r, g, b));
            }
        }
        tex
    }
}

#[inline]
fn hash_u8(x: usize, y: usize) -> u8 {
    let mut v = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    (v ^ (v >> 16)) as u8
}
