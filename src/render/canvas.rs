use super::font::get_glyph;
use super::renderer3d::Render3DState;
use super::texture::Texture;
use crate::math::{Rect2, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const RED: Color = Color::rgb(235, 64, 52);
    pub const GREEN: Color = Color::rgb(52, 235, 116);
    pub const BLUE: Color = Color::rgb(52, 137, 235);
    pub const YELLOW: Color = Color::rgb(255, 230, 0);
    pub const CYAN: Color = Color::rgb(0, 230, 255);
    pub const MAGENTA: Color = Color::rgb(230, 0, 255);
    pub const GRAY: Color = Color::rgb(128, 128, 128);
    pub const DARK_GRAY: Color = Color::rgb(40, 44, 52);
    pub const LIGHT_GRAY: Color = Color::rgb(200, 200, 200);
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);

    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    #[inline]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub const fn hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xFF) as u8,
            g: ((hex >> 8) & 0xFF) as u8,
            b: (hex & 0xFF) as u8,
            a: 255,
        }
    }

    #[inline]
    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    #[inline]
    pub fn blend(self, bg: Color) -> Color {
        if self.a == 255 {
            return self;
        }
        if self.a == 0 {
            return bg;
        }
        let alpha = self.a as f32 / 255.0;
        let inv_alpha = 1.0 - alpha;
        Color {
            r: (self.r as f32 * alpha + bg.r as f32 * inv_alpha) as u8,
            g: (self.g as f32 * alpha + bg.g as f32 * inv_alpha) as u8,
            b: (self.b as f32 * alpha + bg.b as f32 * inv_alpha) as u8,
            a: 255,
        }
    }
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub buffer: Vec<u32>,
    pub depth_buffer: Vec<f32>,
    pub camera_offset: Vec2,
    pub camera_zoom: f32,
    pub camera_override: Option<(Vec2, f32)>,
    pub render_3d: Render3DState,
    pub pending_resize: Option<(usize, usize)>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            buffer: vec![0; width * height],
            depth_buffer: vec![f32::INFINITY; width * height],
            camera_offset: Vec2::ZERO,
            camera_zoom: 1.0,
            camera_override: None,
            render_3d: Render3DState::default(),
            pending_resize: None,
        }
    }

    pub fn request_resize(&mut self, width: usize, height: usize) {
        if width > 0 && height > 0 && (width != self.width || height != self.height) {
            self.pending_resize = Some((width, height));
        }
    }

    pub fn take_pending_resize(&mut self) -> Option<(usize, usize)> {
        self.pending_resize.take()
    }

    pub fn set_camera_override(&mut self, offset: Vec2, zoom: f32) {
        self.camera_offset = offset;
        self.camera_zoom = zoom;
        self.camera_override = Some((offset, zoom));
    }

    pub fn clear_camera_override(&mut self) {
        self.camera_override = None;
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.buffer.resize(width * height, 0);
        self.depth_buffer.resize(width * height, f32::INFINITY);
        self.depth_buffer.fill(f32::INFINITY);
    }

    #[inline]
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.width * self.height * 4];
        self.copy_to_rgba8(&mut out);
        out
    }

    #[inline]
    pub fn copy_to_rgba8(&self, out: &mut Vec<u8>) {
        let req_len = self.width * self.height * 4;
        if out.len() != req_len {
            out.resize(req_len, 0);
        }
        for (i, &pixel) in self.buffer.iter().enumerate() {
            let r = ((pixel >> 16) & 0xFF) as u8;
            let g = ((pixel >> 8) & 0xFF) as u8;
            let b = (pixel & 0xFF) as u8;
            let idx = i * 4;
            out[idx] = r;
            out[idx + 1] = g;
            out[idx + 2] = b;
            out[idx + 3] = 255;
        }
    }

    #[inline]
    pub fn clear(&mut self, color: Color) {
        let val = color.to_u32();
        self.buffer.fill(val);
        self.depth_buffer.fill(f32::INFINITY);
        self.render_3d.triangles_drawn = 0;
    }

    #[inline]
    pub fn world_to_screen(&self, world_pos: Vec2) -> Vec2 {
        let center = Vec2::new(self.width as f32 * 0.5, self.height as f32 * 0.5);
        (world_pos - self.camera_offset) * self.camera_zoom + center
    }

    #[inline]
    pub fn screen_to_world(&self, screen_pos: Vec2) -> Vec2 {
        let center = Vec2::new(self.width as f32 * 0.5, self.height as f32 * 0.5);
        (screen_pos - center) / self.camera_zoom + self.camera_offset
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x >= 0 && (x as usize) < self.width && y >= 0 && (y as usize) < self.height {
            let idx = y as usize * self.width + x as usize;
            if color.a == 255 {
                self.buffer[idx] = color.to_u32();
            } else {
                let current = Color::hex(self.buffer[idx]);
                self.buffer[idx] = color.blend(current).to_u32();
            }
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> Color {
        if x >= 0 && (x as usize) < self.width && y >= 0 && (y as usize) < self.height {
            Color::hex(self.buffer[y as usize * self.width + x as usize])
        } else {
            Color::BLACK
        }
    }

    pub fn draw_line(&mut self, start: Vec2, end: Vec2, color: Color) {
        let mut x0 = start.x.round() as i32;
        let mut y0 = start.y.round() as i32;
        let x1 = end.x.round() as i32;
        let y1 = end.y.round() as i32;

        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.set_pixel(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn draw_rect(&mut self, rect: Rect2, color: Color, filled: bool) {
        let x0 = rect.position.x.round() as i32;
        let y0 = rect.position.y.round() as i32;
        let w = rect.size.x.round() as i32;
        let h = rect.size.y.round() as i32;

        if filled {
            for y in y0..(y0 + h) {
                for x in x0..(x0 + w) {
                    self.set_pixel(x, y, color);
                }
            }
        } else {
            for x in x0..(x0 + w) {
                self.set_pixel(x, y0, color);
                self.set_pixel(x, y0 + h - 1, color);
            }
            for y in y0..(y0 + h) {
                self.set_pixel(x0, y, color);
                self.set_pixel(x0 + w - 1, y, color);
            }
        }
    }

    pub fn draw_circle(&mut self, center: Vec2, radius: f32, color: Color, filled: bool) {
        let cx = center.x.round() as i32;
        let cy = center.y.round() as i32;
        let r = radius.round() as i32;

        if filled {
            for y in -r..=r {
                for x in -r..=r {
                    if x * x + y * y <= r * r {
                        self.set_pixel(cx + x, cy + y, color);
                    }
                }
            }
        } else {
            let mut x = r;
            let mut y = 0;
            let mut err = 0;

            while x >= y {
                self.set_pixel(cx + x, cy + y, color);
                self.set_pixel(cx + y, cy + x, color);
                self.set_pixel(cx - y, cy + x, color);
                self.set_pixel(cx - x, cy + y, color);
                self.set_pixel(cx - x, cy - y, color);
                self.set_pixel(cx - y, cy - x, color);
                self.set_pixel(cx + y, cy - x, color);
                self.set_pixel(cx + x, cy - y, color);

                y += 1;
                err += 1 + 2 * y;
                if 2 * (err - x) + 1 > 0 {
                    x -= 1;
                    err += 1 - 2 * x;
                }
            }
        }
    }

    pub fn draw_text(&mut self, text: &str, position: Vec2, color: Color, scale: usize) {
        let scale = scale.max(1);
        let mut cur_x = position.x.round() as i32;
        let start_y = position.y.round() as i32;

        for ch in text.chars() {
            if ch == '\n' {
                cur_x = position.x.round() as i32;
                continue;
            }
            let glyph = get_glyph(ch);
            for (row_idx, row_byte) in glyph.iter().enumerate() {
                for col_idx in 0..8 {
                    if (row_byte >> (7 - col_idx)) & 1 == 1 {
                        for sy in 0..scale {
                            for sx in 0..scale {
                                self.set_pixel(
                                    cur_x + (col_idx * scale + sx) as i32,
                                    start_y + (row_idx * scale + sy) as i32,
                                    color,
                                );
                            }
                        }
                    }
                }
            }
            cur_x += (8 * scale) as i32;
        }
    }

    pub fn draw_texture(
        &mut self,
        texture: &Texture,
        dest: Rect2,
        src: Option<Rect2>,
        tint: Color,
    ) {
        if dest.size.x <= 0.0 || dest.size.y <= 0.0 || texture.width == 0 || texture.height == 0 {
            return;
        }

        let src_rect = src.unwrap_or_else(|| {
            Rect2::from_xywh(0.0, 0.0, texture.width as f32, texture.height as f32)
        });

        if src_rect.size.x <= 0.0 || src_rect.size.y <= 0.0 {
            return;
        }

        let x_start = (dest.position.x.round() as i32).max(0);
        let x_end = ((dest.position.x + dest.size.x).round() as i32).min(self.width as i32);
        let y_start = (dest.position.y.round() as i32).max(0);
        let y_end = ((dest.position.y + dest.size.y).round() as i32).min(self.height as i32);

        if x_start >= x_end || y_start >= y_end {
            return;
        }

        let inv_dest_w = 1.0 / dest.size.x;
        let inv_dest_h = 1.0 / dest.size.y;

        for dy in y_start..y_end {
            let v = ((dy as f32 - dest.position.y) * inv_dest_h).clamp(0.0, 1.0);
            let tex_y = (src_rect.position.y + v * src_rect.size.y).floor() as i32;
            let tex_y = tex_y.clamp(0, texture.height as i32 - 1) as usize;
            let row_offset = tex_y * texture.width;

            for dx in x_start..x_end {
                let u = ((dx as f32 - dest.position.x) * inv_dest_w).clamp(0.0, 1.0);
                let tex_x = (src_rect.position.x + u * src_rect.size.x).floor() as i32;
                let tex_x = tex_x.clamp(0, texture.width as i32 - 1) as usize;

                let tex_pixel = texture.pixels[row_offset + tex_x];
                let tex_a = ((tex_pixel >> 24) & 0xFF) as u8;
                if tex_a == 0 {
                    continue;
                }

                let tex_r = ((tex_pixel >> 16) & 0xFF) as u8;
                let tex_g = ((tex_pixel >> 8) & 0xFF) as u8;
                let tex_b = (tex_pixel & 0xFF) as u8;

                let r = ((tex_r as u16 * tint.r as u16) / 255) as u8;
                let g = ((tex_g as u16 * tint.g as u16) / 255) as u8;
                let b = ((tex_b as u16 * tint.b as u16) / 255) as u8;
                let a = ((tex_a as u16 * tint.a as u16) / 255) as u8;

                self.set_pixel(dx, dy, Color::rgba(r, g, b, a));
            }
        }
    }

    pub fn draw_text_shadow(
        &mut self,
        text: &str,
        position: Vec2,
        color: Color,
        shadow: Color,
        scale: usize,
    ) {
        let s = scale.max(1) as f32;
        self.draw_text(text, position + Vec2::new(s, s), shadow, scale);
        self.draw_text(text, position, color, scale);
    }

    pub fn draw_panel(&mut self, rect: Rect2, bg: Color, border: Color) {
        self.draw_rect(rect, bg, true);
        self.draw_rect(rect, border, false);
    }

    pub fn draw_bar(
        &mut self,
        rect: Rect2,
        ratio: f32,
        fill: Color,
        track: Color,
        border: Color,
    ) {
        self.draw_rect(rect, track, true);
        let r = ratio.clamp(0.0, 1.0);
        let inner_w = (rect.size.x - 2.0).max(0.0) * r;
        let inner_h = (rect.size.y - 2.0).max(0.0);
        if inner_w >= 1.0 && inner_h >= 1.0 {
            self.draw_rect(
                Rect2::from_xywh(rect.position.x + 1.0, rect.position.y + 1.0, inner_w, inner_h),
                fill,
                true,
            );
            if inner_h >= 3.0 {
                let hi = Color::rgba(
                    fill.r.saturating_add(40),
                    fill.g.saturating_add(40),
                    fill.b.saturating_add(40),
                    fill.a,
                );
                self.draw_rect(
                    Rect2::from_xywh(rect.position.x + 1.0, rect.position.y + 1.0, inner_w, 1.0),
                    hi,
                    true,
                );
            }
        }
        self.draw_rect(rect, border, false);
    }

    pub fn apply_tint_overlay(&mut self, color: Color) {
        if color.a == 0 || self.buffer.is_empty() {
            return;
        }
        let a = color.a as u32;
        let inv_a = 255 - a;
        let tr = color.r as u32 * a;
        let tg = color.g as u32 * a;
        let tb = color.b as u32 * a;
        for px in &mut self.buffer {
            let r = (*px >> 16) & 0xFF;
            let g = (*px >> 8) & 0xFF;
            let b = *px & 0xFF;
            let nr = (tr + r * inv_a) >> 8;
            let ng = (tg + g * inv_a) >> 8;
            let nb = (tb + b * inv_a) >> 8;
            *px = (nr << 16) | (ng << 8) | nb;
        }
    }
}
