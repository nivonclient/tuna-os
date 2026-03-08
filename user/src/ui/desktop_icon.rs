// user/src/ui/desktop_icon.rs — Desktop shortcut icons with hover, select, and ICO support.

extern crate alloc;
use alloc::vec::Vec;

use crate::apps::launcher::AppId;
use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;
use crate::gfx::font::GLYPH_H;
use crate::theme::*;

// ── Icon image cache ──────────────────────────────────────────────────────────
//
// If the kernel exposes a VFS we can call a read syscall and parse .ico files
// via gfx::ico::parse_ico.  Here we define a slot that stores the decoded
// ARGB pixel data at ICON_IMG_SIZE × ICON_IMG_SIZE.  On systems where no
// filesystem is available the slot stays None and a coloured fallback is used.

struct IconImage {
    pixels: Vec<u32>, // ARGB, ICON_IMG_SIZE × ICON_IMG_SIZE
    w: u32,
    h: u32,
}

// ── Single icon ───────────────────────────────────────────────────────────────

pub struct DesktopIcon {
    pub x: i32,
    pub y: i32,
    pub app: AppId,
    pub label: &'static str,
    hovered: bool,
    selected: bool,
    image: Option<IconImage>, // None → use built-in vector art
}

impl DesktopIcon {
    pub fn new(x: i32, y: i32, app: AppId, label: &'static str) -> Self {
        Self {
            x,
            y,
            app,
            label,
            hovered: false,
            selected: false,
            image: None,
        }
    }

    /// Try to load an .ico file from raw bytes (e.g. embedded via include_bytes!).
    pub fn load_ico(&mut self, data: &[u8]) {
        use crate::gfx::ico::parse_ico;
        if let Some((pixels, w, h)) = parse_ico(data, ICON_IMG_SIZE as u32) {
            self.image = Some(IconImage { pixels, w, h });
        }
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + ICON_AREA_W && py >= self.y && py < self.y + ICON_AREA_H
    }

    pub fn set_hovered(&mut self, v: bool) {
        self.hovered = v;
    }
    pub fn set_selected(&mut self, v: bool) {
        self.selected = v;
    }

    pub fn draw(&self, screen: &mut Canvas) {
        let icon_x = self.x + (ICON_AREA_W - ICON_IMG_SIZE) / 2;
        let icon_y = self.y + 4;

        // ── Selection / hover background ─────────────────────────────────────
        if self.selected {
            screen.fill_rect_alpha(self.x, self.y, ICON_AREA_W, ICON_AREA_H, ICON_SEL_BG);
        } else if self.hovered {
            screen.fill_rect_alpha(
                self.x,
                self.y,
                ICON_AREA_W,
                ICON_AREA_H,
                Color::from_argb(50, 0xFF, 0xFF, 0xFF),
            );
        }

        // ── Icon image ────────────────────────────────────────────────────────
        if let Some(ref img) = self.image {
            // Decoded ICO: blit with alpha, scaled to ICON_IMG_SIZE if needed
            if img.w == ICON_IMG_SIZE as u32 && img.h == ICON_IMG_SIZE as u32 {
                screen.blit_argb(
                    &img.pixels.as_slice(),
                    img.w as i32,
                    img.h as i32,
                    icon_x,
                    icon_y,
                );
            } else {
                // Build a temporary canvas and scale-blit it
                let mut tmp = Canvas::new(img.w as usize, img.h as usize);
                {
                    let raw = tmp.raw_buf_mut();
                    for (i, &px) in img.pixels.iter().enumerate() {
                        if i < raw.len() {
                            raw[i] = px;
                        }
                    }
                } // raw borrow ends here
                screen.blit_scaled(&tmp, icon_x, icon_y, ICON_IMG_SIZE, ICON_IMG_SIZE);
            }
        } else {
            // ── Built-in vector-style fallback icon ───────────────────────────
            self.draw_fallback_icon(screen, icon_x, icon_y);
        }

        // ── Label ─────────────────────────────────────────────────────────────
        let label_y = icon_y + ICON_IMG_SIZE + 3;

        // Word-wrap label to two lines if wider than ICON_AREA_W
        let max_chars = (ICON_AREA_W / 8) as usize;
        let line1: &str;
        let line2: Option<&str>;
        if self.label.len() <= max_chars {
            line1 = self.label;
            line2 = None;
        } else {
            // Find last space before max_chars
            let split = self.label[..max_chars].rfind(' ').unwrap_or(max_chars);
            line1 = &self.label[..split];
            line2 = Some(self.label[split..].trim());
        }

        self.draw_label_line(screen, line1, label_y);
        if let Some(l2) = line2 {
            self.draw_label_line(screen, l2, label_y + GLYPH_H as i32 + 1);
        }
    }

    fn draw_label_line(&self, screen: &mut Canvas, text: &str, y: i32) {
        let tw = Canvas::text_width(text);
        let lx = self.x + (ICON_AREA_W - tw) / 2;
        // Translucent background pill for readability
        screen.fill_rect_alpha(lx - 2, y - 1, tw + 4, GLYPH_H as i32 + 2, ICON_LABEL_BG);
        screen.draw_text(lx, y, text, ICON_LABEL);
    }

    fn draw_fallback_icon(&self, screen: &mut Canvas, ix: i32, iy: i32) {
        let sz = ICON_IMG_SIZE;

        // ── App-specific vector art ───────────────────────────────────────────
        match self.app {
            AppId::TicTacToe => {
                // White rounded square background
                screen.fill_rect_rounded(ix, iy, sz, sz, 6, Color::from_rgb(0x28, 0x58, 0xD8));
                screen.draw_border_raised(ix, iy, sz, sz);

                let c = Color::from_rgb(0xFF, 0xFF, 0xFF);
                let p = sz / 8; // padding
                let g = sz / 3; // grid cell size

                // Grid lines
                screen.fill_rect(ix + g, iy + p, 3, sz - 2 * p, c);
                screen.fill_rect(ix + 2 * g, iy + p, 3, sz - 2 * p, c);
                screen.fill_rect(ix + p, iy + g, sz - 2 * p, 3, c);
                screen.fill_rect(ix + p, iy + 2 * g, sz - 2 * p, 3, c);

                // X in top-left cell
                let x0 = ix + p + 3;
                let y0 = iy + p + 3;
                let xs = g - p - 3;
                screen.draw_line(x0, y0, x0 + xs, y0 + xs, Color::from_rgb(0xFF, 0xEE, 0x44));
                screen.draw_line(x0 + xs, y0, x0, y0 + xs, Color::from_rgb(0xFF, 0xEE, 0x44));

                // O in centre cell
                let cx = ix + g + g / 2;
                let cy = iy + g + g / 2;
                let r = g / 2 - 4;
                for d in -2..=2i32 {
                    screen.fill_circle(cx, cy, r + d, Color::TRANSPARENT);
                }
                draw_circle_ring(screen, cx, cy, r, 3, Color::from_rgb(0xFF, 0x88, 0x44));
            }

            AppId::Chess => {
                // Dark board background
                screen.fill_rect_rounded(ix, iy, sz, sz, 4, Color::from_rgb(0x60, 0x38, 0x10));
                screen.draw_border_raised(ix, iy, sz, sz);

                // Mini 4×4 chess board
                let sq = sz / 6;
                let bx = ix + (sz - sq * 4) / 2;
                let by = iy + (sz - sq * 4) / 2;
                for r in 0..4i32 {
                    for f in 0..4i32 {
                        let col = if (r + f) % 2 == 0 {
                            Color::from_rgb(0xF0, 0xD9, 0xB5)
                        } else {
                            Color::from_rgb(0xB5, 0x88, 0x63)
                        };
                        screen.fill_rect(bx + f * sq, by + r * sq, sq, sq, col);
                    }
                }

                // White king silhouette on board centre
                let kx = bx + sq + sq / 2 - 3;
                let ky = by + sq;
                screen.fill_rect(kx, ky + 2, 8, 12, Color::from_rgb(0xF8, 0xF8, 0xF8));
                screen.fill_rect(kx - 2, ky + 2, 12, 3, Color::from_rgb(0xF8, 0xF8, 0xF8));
                screen.fill_rect(kx + 2, ky - 2, 3, 8, Color::from_rgb(0xF8, 0xF8, 0xF8));
            }
        }
    }
}

/// Draw a filled ring (thick circle) using concentric circles.
fn draw_circle_ring(canvas: &mut Canvas, cx: i32, cy: i32, r: i32, thickness: i32, c: Color) {
    for dr in 0..=thickness {
        let ri = r - dr;
        if ri <= 0 {
            continue;
        }
        // Bresenham circle
        let mut x = ri;
        let mut y = 0i32;
        let mut err = 0i32;
        while x >= y {
            for &(px, py) in &[
                (cx + x, cy + y),
                (cx + y, cy + x),
                (cx - y, cy + x),
                (cx - x, cy + y),
                (cx - x, cy - y),
                (cx - y, cy - x),
                (cx + y, cy - x),
                (cx + x, cy - y),
            ] {
                canvas.set_pixel(px, py, c);
            }
            y += 1;
            err += 2 * y + 1;
            if err > 0 {
                x -= 1;
                err -= 2 * x + 1;
            }
        }
    }
}

// ── Icon collection ───────────────────────────────────────────────────────────

pub struct DesktopIcons {
    pub icons: Vec<DesktopIcon>,
}

impl DesktopIcons {
    pub fn new() -> Self {
        let mut icons = Vec::new();

        // Column 1: games
        icons.push(DesktopIcon::new(14, 14, AppId::TicTacToe, "Tic-Tac-Toe"));
        icons.push(DesktopIcon::new(14, 100, AppId::Chess, "Chess"));

        // (More apps would be appended here as APPS grows)

        Self { icons }
    }

    /// Load .ico data into a named icon.  Call after new().
    /// `name` matches the icon label string.
    pub fn load_ico_for(&mut self, label: &str, data: &[u8]) {
        for icon in &mut self.icons {
            if icon.label == label {
                icon.load_ico(data);
            }
        }
    }

    pub fn draw(&self, screen: &mut Canvas) {
        for icon in &self.icons {
            icon.draw(screen);
        }
    }

    pub fn handle_hover(&mut self, mx: i32, my: i32) {
        for icon in &mut self.icons {
            icon.set_hovered(icon.contains(mx, my));
        }
    }

    /// Returns the AppId of the clicked icon (single-click to launch).
    pub fn handle_click(&mut self, mx: i32, my: i32) -> Option<AppId> {
        let mut launched = None;
        for icon in &mut self.icons {
            if icon.contains(mx, my) {
                icon.set_selected(true);
                launched = Some(icon.app);
            } else {
                icon.set_selected(false);
            }
        }
        launched
    }

    pub fn deselect_all(&mut self) {
        for icon in &mut self.icons {
            icon.set_selected(false);
        }
    }
}
