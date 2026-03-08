// user/src/desktop.rs — Desktop environment: wallpaper, icon grid, right-click menu.

extern crate alloc;
use alloc::vec::Vec;

use crate::apps::launcher::AppId;
use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;
use crate::gfx::font::GLYPH_H;
use crate::theme::*;
use crate::ui::desktop_icon::DesktopIcons;

// ── Context menu (right-click on desktop) ─────────────────────────────────────

const CTX_W: i32 = 160;
const CTX_ITEM: i32 = 22;

#[derive(PartialEq)]
enum CtxItem {
    Refresh,
    Arrange,
}

struct ContextMenu {
    open: bool,
    x: i32,
    y: i32,
    hovered: Option<usize>,
    items: &'static [&'static str],
}

impl ContextMenu {
    fn new() -> Self {
        Self {
            open: false,
            x: 0,
            y: 0,
            hovered: None,
            items: &["Arrange Icons", "Refresh"],
        }
    }

    fn open_at(&mut self, x: i32, y: i32, sw: i32, sh: i32) {
        // Keep menu inside screen bounds
        self.x = (x).min(sw - CTX_W - 2);
        self.y = (y).min(sh - TASKBAR_H - (self.items.len() as i32 * CTX_ITEM) - 4);
        self.open = true;
        self.hovered = None;
    }

    fn draw(&self, screen: &mut Canvas) {
        if !self.open {
            return;
        }
        let h = self.items.len() as i32 * CTX_ITEM + 4;

        // Shadow
        screen.fill_rect_alpha(
            self.x + 3,
            self.y + 3,
            CTX_W,
            h,
            Color::from_argb(90, 0, 0, 0),
        );

        // Background
        screen.fill_rect(self.x, self.y, CTX_W, h, Color::from_rgb(0xF4, 0xF4, 0xF4));
        screen.draw_border_raised(self.x, self.y, CTX_W, h);

        for (i, &label) in self.items.iter().enumerate() {
            let iy = self.y + 2 + i as i32 * CTX_ITEM;
            if self.hovered == Some(i) {
                screen.fill_rect(self.x + 2, iy, CTX_W - 4, CTX_ITEM, SELECTION_BG);
                screen.draw_text(
                    self.x + 10,
                    iy + (CTX_ITEM - GLYPH_H as i32) / 2,
                    label,
                    SELECTION_FG,
                );
            } else {
                screen.draw_text(
                    self.x + 10,
                    iy + (CTX_ITEM - GLYPH_H as i32) / 2,
                    label,
                    TEXT_NORMAL,
                );
            }
        }
    }

    fn handle_hover(&mut self, mx: i32, my: i32) {
        if !self.open {
            return;
        }
        self.hovered = None;
        let h = self.items.len() as i32 * CTX_ITEM + 4;
        if mx >= self.x && mx < self.x + CTX_W && my >= self.y && my < self.y + h {
            let row = ((my - self.y - 2) / CTX_ITEM) as usize;
            if row < self.items.len() {
                self.hovered = Some(row);
            }
        }
    }

    /// Returns index of clicked item, or None.  Closes the menu.
    fn handle_click(&mut self, mx: i32, my: i32) -> Option<usize> {
        if !self.open {
            return None;
        }
        let h = self.items.len() as i32 * CTX_ITEM + 4;
        if mx >= self.x && mx < self.x + CTX_W && my >= self.y && my < self.y + h {
            let row = ((my - self.y - 2) / CTX_ITEM) as usize;
            self.open = false;
            if row < self.items.len() {
                return Some(row);
            }
        }
        self.open = false;
        None
    }

    fn contains(&self, mx: i32, my: i32) -> bool {
        if !self.open {
            return false;
        }
        let h = self.items.len() as i32 * CTX_ITEM + 4;
        mx >= self.x && mx < self.x + CTX_W && my >= self.y && my < self.y + h
    }
}

// ── Desktop ───────────────────────────────────────────────────────────────────

pub struct Desktop {
    pub icons: DesktopIcons,
    ctx_menu: ContextMenu,
    screen_w: i32,
    screen_h: i32,
    /// Pre-computed hill curve: y_offset per x column (screen pixels from hill_base).
    hill_curve: Vec<i32>,
    hill_base: i32, // y of flat hill background before the curve is applied
}

impl Desktop {
    pub fn new(sw: i32, sh: i32) -> Self {
        let usable_h = sh - TASKBAR_H;
        let hill_base = usable_h * 2 / 3 - 30;
        let mid = sw / 2;
        let depth = 50i32;

        // Build hill curve once
        let mut hill_curve = Vec::with_capacity(sw as usize);
        for px in 0..sw {
            let dx = px - mid;
            // Parabola clamped so it doesn't go below zero
            let norm = (dx * 256) / ((sw / 2).max(1));
            let curve = (depth - (depth * norm * norm) / (256 * 256)).max(0);
            hill_curve.push(curve);
        }

        Self {
            icons: DesktopIcons::new(),
            ctx_menu: ContextMenu::new(),
            screen_w: sw,
            screen_h: sh,
            hill_curve,
            hill_base,
        }
    }

    // ── Draw ─────────────────────────────────────────────────────────────────

    pub fn draw(&self, screen: &mut Canvas) {
        let w = self.screen_w;
        let h = self.screen_h - TASKBAR_H;

        // ── Sky ──────────────────────────────────────────────────────────────
        screen.fill_rect_gradient_v(0, 0, w, h, DESKTOP_SKY_TOP, DESKTOP_SKY_BTM);

        // ── Green hill base ───────────────────────────────────────────────────
        screen.fill_rect_gradient_v(
            0,
            self.hill_base,
            w,
            h - self.hill_base,
            DESKTOP_GRASS_TOP,
            DESKTOP_GRASS_BTM,
        );

        // ── Hill curve overlay (column by column) ─────────────────────────────
        for (px, &curve) in self.hill_curve.iter().enumerate() {
            let arc_y = self.hill_base - curve;
            // Sky-to-grass transition smoothly within a narrow band
            for dy in 0..4i32 {
                let blend = (dy * 64) as u32; // 0..255
                let col = DESKTOP_SKY_BTM.lerp(DESKTOP_GRASS_TOP, blend);
                screen.set_pixel(px as i32, arc_y + dy, col);
            }
            // Solid grass below the blend band
            screen.fill_rect(px as i32, arc_y + 4, 1, h - arc_y - 4, DESKTOP_GRASS_TOP);
        }

        // ── Clouds ────────────────────────────────────────────────────────────
        self.draw_cloud(screen, w / 8, h / 8, 90, 32);
        self.draw_cloud(screen, w * 5 / 12, h / 12, 130, 42);
        self.draw_cloud(screen, w * 3 / 4, h * 3 / 16, 80, 28);
        self.draw_cloud(screen, w * 11 / 12, h / 6, 60, 22);

        // ── Desktop icons ─────────────────────────────────────────────────────
        self.icons.draw(screen);

        // ── Right-click context menu ──────────────────────────────────────────
        self.ctx_menu.draw(screen);

        // ── Watermark ─────────────────────────────────────────────────────────
        let wm_text = "TunaOS v0.1";
        let tw = Canvas::text_width(wm_text);
        screen.draw_text(
            w - tw - 8,
            h - GLYPH_H as i32 - 6,
            wm_text,
            Color::from_argb(80, 0xFF, 0xFF, 0xFF),
        );
    }

    fn draw_cloud(&self, screen: &mut Canvas, cx: i32, cy: i32, w: i32, h: i32) {
        let c = Color::from_argb(210, 0xFF, 0xFF, 0xFF);
        let edge = Color::from_argb(120, 0xFF, 0xFF, 0xFF);
        // Main body
        screen.fill_rect_rounded(cx - w / 2, cy - h / 2, w, h, h / 2, c);
        // Left puff
        screen.fill_rect_rounded(cx - w * 2 / 5, cy - h - h / 3, w / 3, h * 2 / 3, h / 3, c);
        // Centre puff (taller)
        screen.fill_rect_rounded(cx - w / 8, cy - h * 4 / 5, w * 2 / 5, h, h / 3, c);
        // Right puff
        screen.fill_rect_rounded(cx + w / 6, cy - h * 3 / 5, w / 4, h * 2 / 3, h / 4, c);
        // Soft edge glow
        screen.fill_rect_rounded(
            cx - w / 2 - 2,
            cy - h / 2 - 2,
            w + 4,
            h + 4,
            h / 2 + 2,
            edge,
        );
    }

    // ── Input ─────────────────────────────────────────────────────────────────

    pub fn handle_hover(&mut self, mx: i32, my: i32) {
        self.icons.handle_hover(mx, my);
        self.ctx_menu.handle_hover(mx, my);
    }

    /// Left-click.  Returns Some(AppId) if an icon was activated.
    pub fn handle_left_click(&mut self, mx: i32, my: i32) -> Option<AppId> {
        // Context menu takes priority
        if self.ctx_menu.contains(mx, my) {
            self.ctx_menu.handle_click(mx, my); // dismiss
            return None;
        }
        self.ctx_menu.open = false;

        // Icons
        self.icons.handle_click(mx, my)
    }

    /// Right-click — opens context menu.
    pub fn handle_right_click(&mut self, mx: i32, my: i32) {
        self.ctx_menu.open_at(mx, my, self.screen_w, self.screen_h);
        self.icons.deselect_all();
    }

    pub fn close_menus(&mut self) {
        self.ctx_menu.open = false;
    }
}
