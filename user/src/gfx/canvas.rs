// user/src/gfx/canvas.rs — ARGB8888 software-rendered back-buffer.

extern crate alloc;
use alloc::vec;
use alloc::vec::Vec;

use super::color::Color;
use super::font::{FONT, GLYPH_H, GLYPH_W};

pub struct Canvas {
    buf: Vec<u32>,
    width: usize,
    height: usize,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            buf: vec![0xFF00_0000; w * h],
            width: w,
            height: h,
        }
    }

    #[inline]
    pub fn width(&self) -> usize {
        self.width
    }
    #[inline]
    pub fn height(&self) -> usize {
        self.height
    }
    #[inline]
    pub fn buf_ptr(&self) -> *const u32 {
        self.buf.as_ptr()
    }

    // ── Pixel ────────────────────────────────────────────────────────────────

    #[inline(always)]
    pub fn set_pixel(&mut self, x: i32, y: i32, c: Color) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.buf[y as usize * self.width + x as usize] = c.0;
        }
    }

    #[inline(always)]
    pub fn get_pixel(&self, x: i32, y: i32) -> Color {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            Color(self.buf[y as usize * self.width + x as usize])
        } else {
            Color::BLACK
        }
    }

    // ── Fill ops ─────────────────────────────────────────────────────────────

    pub fn clear(&mut self, c: Color) {
        self.buf.fill(c.0);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(self.width as i32).max(0) as usize;
        let y1 = (y + h).min(self.height as i32).max(0) as usize;
        for row in y0..y1 {
            let base = row * self.width;
            self.buf[base + x0..base + x1].fill(c.0);
        }
    }

    pub fn fill_rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 || c.a() == 0 {
            return;
        }
        if c.a() == 255 {
            return self.fill_rect(x, y, w, h, c);
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32);
        let y1 = (y + h).min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = py as usize * self.width + px as usize;
                let dst = Color(self.buf[idx]);
                self.buf[idx] = dst.blend(c).0;
            }
        }
    }

    pub fn fill_rect_gradient_h(&mut self, x: i32, y: i32, w: i32, h: i32, l: Color, r: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        for col in 0..w {
            let t = (col as u32 * 256) / (w as u32).max(1);
            let c = l.lerp(r, t);
            self.fill_rect(x + col, y, 1, h, c);
        }
    }

    pub fn fill_rect_gradient_v(&mut self, x: i32, y: i32, w: i32, h: i32, t: Color, b: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        for row in 0..h {
            let frac = (row as u32 * 256) / (h as u32).max(1);
            let c = t.lerp(b, frac);
            self.fill_rect(x, y + row, w, 1, c);
        }
    }

    pub fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.fill_rect(x, y, w, 1, c);
        self.fill_rect(x, y + h - 1, w, 1, c);
        self.fill_rect(x, y, 1, h, c);
        self.fill_rect(x + w - 1, y, 1, h, c);
    }

    // 3-D raised/sunken border (Windows style)
    pub fn draw_border_raised(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let hi = Color::from_rgb(0xFF, 0xFF, 0xFF);
        let lo = Color::from_rgb(0x80, 0x80, 0x80);
        let dk = Color::from_rgb(0x00, 0x00, 0x00);
        let mid = Color::from_rgb(0xD4, 0xD0, 0xC8);
        self.fill_rect(x, y, w - 1, 1, hi);
        self.fill_rect(x, y, 1, h - 1, hi);
        self.fill_rect(x + 1, y + 1, w - 2, 1, mid.lighten(40));
        self.fill_rect(x + 1, y + 1, 1, h - 2, mid.lighten(40));
        self.fill_rect(x + 1, y + h - 2, w - 2, 1, lo);
        self.fill_rect(x + w - 2, y + 1, 1, h - 2, lo);
        self.fill_rect(x, y + h - 1, w, 1, dk);
        self.fill_rect(x + w - 1, y, 1, h, dk);
    }

    pub fn draw_border_sunken(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let hi = Color::from_rgb(0xFF, 0xFF, 0xFF);
        let lo = Color::from_rgb(0x80, 0x80, 0x80);
        let dk = Color::from_rgb(0x40, 0x40, 0x40);
        self.fill_rect(x, y, w - 1, 1, dk);
        self.fill_rect(x, y, 1, h - 1, dk);
        self.fill_rect(x + 1, y + 1, w - 2, 1, lo);
        self.fill_rect(x + 1, y + 1, 1, h - 2, lo);
        self.fill_rect(x + 1, y + h - 2, w - 2, 1, hi);
        self.fill_rect(x + w - 2, y + 1, 1, h - 2, hi);
        self.fill_rect(x, y + h - 1, w, 1, hi);
        self.fill_rect(x + w - 1, y, 1, h, hi);
    }

    pub fn fill_rect_rounded(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: Color) {
        if r <= 0 {
            return self.fill_rect(x, y, w, h, c);
        }
        let r2 = r * r;
        self.fill_rect(x + r, y, w - 2 * r, h, c);
        self.fill_rect(x, y + r, r, h - 2 * r, c);
        self.fill_rect(x + w - r, y + r, r, h - 2 * r, c);
        for dy in 0..=r {
            for dx in 0..=r {
                if dx * dx + dy * dy <= r2 {
                    self.set_pixel(x + r - dx, y + r - dy, c);
                    self.set_pixel(x + w - 1 - r + dx, y + r - dy, c);
                    self.set_pixel(x + r - dx, y + h - 1 - r + dy, c);
                    self.set_pixel(x + w - 1 - r + dx, y + h - 1 - r + dy, c);
                }
            }
        }
    }

    // ── Lines ────────────────────────────────────────────────────────────────

    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: Color) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1i32 } else { -1 };
        let sy = if y0 < y1 { 1i32 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_pixel(x0, y0, c);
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

    pub fn fill_circle(&mut self, cx: i32, cy: i32, radius: i32, c: Color) {
        for dy in -radius..=radius {
            let hw = {
                let v = radius * radius - dy * dy;
                if v < 0 {
                    0
                } else {
                    let mut s = 0i32;
                    let t = v;
                    while s * s < t {
                        s += 1;
                    }
                    if s * s > t {
                        s -= 1;
                    }
                    s
                }
            };
            self.fill_rect(cx - hw, cy + dy, 2 * hw + 1, 1, c);
        }
    }

    // ── Text ─────────────────────────────────────────────────────────────────

    pub fn draw_char(&mut self, x: i32, y: i32, ch: char, fg: Color) -> i32 {
        let idx = ch as usize;
        if idx >= 128 {
            return GLYPH_W as i32;
        }
        let glyph = &FONT[idx];
        for row in 0..GLYPH_H {
            let bits = glyph[row];
            for col in 0..GLYPH_W {
                if bits & (0x80 >> col) != 0 {
                    self.set_pixel(x + col as i32, y + row as i32, fg);
                }
            }
        }
        GLYPH_W as i32
    }

    pub fn draw_text(&mut self, x: i32, y: i32, text: &str, fg: Color) -> i32 {
        let mut cx = x;
        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            cx += self.draw_char(cx, y, ch, fg);
        }
        cx
    }

    /// Draw text with a 1-pixel dark shadow for readability on any background.
    pub fn draw_text_shadow(&mut self, x: i32, y: i32, text: &str, fg: Color) {
        self.draw_text(x + 1, y + 1, text, Color::from_argb(120, 0, 0, 0));
        self.draw_text(x, y, text, fg);
    }

    pub fn draw_text_bg(&mut self, x: i32, y: i32, text: &str, fg: Color, bg: Color) {
        let w = Self::text_width(text);
        self.fill_rect(x, y, w, GLYPH_H as i32, bg);
        self.draw_text(x, y, text, fg);
    }

    pub fn text_width(text: &str) -> i32 {
        text.chars().count() as i32 * GLYPH_W as i32
    }

    // ── Blit ─────────────────────────────────────────────────────────────────

    pub fn blit(&mut self, src: &Canvas, dx: i32, dy: i32) {
        let sw = src.width as i32;
        let sh = src.height as i32;
        let x0 = dx.max(0);
        let y0 = dy.max(0);
        let x1 = (dx + sw).min(self.width as i32);
        let y1 = (dy + sh).min(self.height as i32);
        for row in y0..y1 {
            let src_row = (row - dy) as usize;
            let dst_row = row as usize;
            let col0 = (x0 - dx) as usize;
            let col1 = (x1 - dx) as usize;
            let dst_off = dst_row * self.width + x0 as usize;
            let src_off = src_row * src.width + col0;
            let len = col1 - col0;
            self.buf[dst_off..dst_off + len].copy_from_slice(&src.buf[src_off..src_off + len]);
        }
    }

    /// Blit a raw ARGB pixel slice (e.g., from an ICO) at (dx, dy).
    pub fn blit_argb(&mut self, pixels: &[u32], src_w: i32, src_h: i32, dx: i32, dy: i32) {
        for row in 0..src_h {
            for col in 0..src_w {
                let px = Color(pixels[(row * src_w + col) as usize]);
                if px.a() == 0 {
                    continue;
                }
                let dst_x = dx + col;
                let dst_y = dy + row;
                if px.a() == 255 {
                    self.set_pixel(dst_x, dst_y, px);
                } else {
                    let bg = self.get_pixel(dst_x, dst_y);
                    self.set_pixel(dst_x, dst_y, bg.blend(px));
                }
            }
        }
    }

    /// Scale-blit a source canvas into a destination rectangle.
    pub fn blit_scaled(&mut self, src: &Canvas, dx: i32, dy: i32, dw: i32, dh: i32) {
        if dw <= 0 || dh <= 0 {
            return;
        }
        let sw = src.width as i32;
        let sh = src.height as i32;
        for row in 0..dh {
            for col in 0..dw {
                let sx = (col * sw) / dw;
                let sy = (row * sh) / dh;
                let px = Color(src.buf[sy as usize * src.width + sx as usize]);
                self.set_pixel(dx + col, dy + row, px);
            }
        }
    }
    // Raw buffer access (for ICO blitting and external pixel writes)
    pub fn raw_buf_mut(&mut self) -> &mut [u32] {
        self.buf.as_mut_slice()
    }
    pub fn _raw_buf_mut_impl(&mut self) -> &mut [u32] {
        self.buf.as_mut_slice()
    }
}
