// user/src/ui/start_menu.rs — Windows XP-style start menu.
//
// Layout:
//   ┌──────────────────────────────────────────┐
//   │ [blue header strip]  User Name           │  28px
//   ├──────────────────────────────────────────┤
//   │ [L]│ pinned apps (top section)           │
//   │ e  │─────────────────────────────────────│ sep
//   │ f  │ all apps list (scrollable future)   │
//   │ t  │─────────────────────────────────────│ sep
//   │    │ Shut Down …  │  Restart             │
//   └────┴─────────────────────────────────────┘
//   Left strip: coloured gradient, branding text drawn vertically.

extern crate alloc;
use alloc::vec::Vec;

use crate::apps::launcher::{AppEntry, AppId, APPS};
use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;
use crate::gfx::font::GLYPH_H;
use crate::theme::*;

// ── Sizing ────────────────────────────────────────────────────────────────────

const HEADER_H: i32 = 36;
const LEFT_W: i32 = 52;
const ITEM_H: i32 = 30;
const SEP_H: i32 = 10;
const FOOTER_H: i32 = 36;

/// Total menu height (computed once from item count).
fn menu_height() -> i32 {
    HEADER_H + APPS.len() as i32 * ITEM_H + 2 * SEP_H + FOOTER_H
}

// ── Menu action ───────────────────────────────────────────────────────────────

pub enum MenuAction {
    None,
    LaunchApp(AppId),
    Shutdown,
    Restart,
    Dismiss,
}

// ── Individual menu item ──────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum ItemKind {
    App(usize), // index into APPS
    Separator,
    Shutdown,
    Restart,
}

struct MenuItem {
    kind: ItemKind,
    y: i32, // y within menu (screen-relative)
    height: i32,
}

// ── Start menu ────────────────────────────────────────────────────────────────

pub struct StartMenu {
    pub open: bool,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    items: Vec<MenuItem>,
    hovered: Option<usize>, // index into self.items
}

impl StartMenu {
    pub fn new(_screen_w: i32, screen_h: i32) -> Self {
        let w = MENU_W;
        let h = menu_height();
        let x = 2;
        let y = screen_h - TASKBAR_H - h;
        let items = build_items(y);

        Self {
            open: false,
            x,
            y,
            w,
            h,
            items,
            hovered: None,
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.hovered = None;
    }
    pub fn close(&mut self) {
        self.open = false;
        self.hovered = None;
    }

    pub fn bounds_contain(&self, mx: i32, my: i32) -> bool {
        self.open && mx >= self.x && mx < self.x + self.w && my >= self.y && my < self.y + self.h
    }

    // ── Draw ─────────────────────────────────────────────────────────────────

    pub fn draw(&self, screen: &mut Canvas) {
        if !self.open {
            return;
        }
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);

        // ── Drop shadow ───────────────────────────────────────────────────────
        screen.fill_rect_alpha(x + 4, y + 4, w, h, Color::from_argb(100, 0, 0, 0));

        // ── Outer frame ───────────────────────────────────────────────────────
        screen.fill_rect(x, y, w, h, MENU_BG);
        screen.draw_border_raised(x, y, w, h);

        // ── Left colour strip ─────────────────────────────────────────────────
        screen.fill_rect_gradient_v(x + 2, y + 2, LEFT_W, h - 4, MENU_PANEL_L, MENU_PANEL_R);

        // Branding text on strip (vertical, bottom-to-top)
        let brand = "TunaOS";
        for (i, ch) in brand.chars().enumerate() {
            let lc = [ch as u8];
            let ls: &str = unsafe { core::str::from_utf8_unchecked(&lc) };
            let gx = x + (LEFT_W - 8) / 2 + 2;
            let gy = y + h - 30 - i as i32 * 10;
            screen.draw_text(gx, gy, ls, MENU_TEXT_PANEL);
        }

        // ── Header strip ──────────────────────────────────────────────────────
        screen.fill_rect_gradient_h(
            x + LEFT_W,
            y + 2,
            w - LEFT_W - 2,
            HEADER_H,
            Color::from_rgb(0x08, 0x28, 0x80),
            Color::from_rgb(0x28, 0x60, 0xC0),
        );
        screen.draw_text(
            x + LEFT_W + 10,
            y + (HEADER_H - GLYPH_H as i32) / 2 + 2,
            "User",
            MENU_TEXT_PANEL,
        );

        // ── Section separator line ────────────────────────────────────────────
        let sep1_y = y + HEADER_H;
        screen.fill_rect(x + LEFT_W, sep1_y, w - LEFT_W, 2, MENU_SEP);

        // ── Items ─────────────────────────────────────────────────────────────
        for (idx, item) in self.items.iter().enumerate() {
            self.draw_item(screen, item, idx);
        }

        // ── Footer separator ──────────────────────────────────────────────────
        let footer_sep_y = y + h - FOOTER_H - 2;
        screen.fill_rect(x + LEFT_W, footer_sep_y, w - LEFT_W, 1, MENU_SEP.darken(30));
        screen.fill_rect(x + LEFT_W, footer_sep_y + 1, w - LEFT_W, 1, Color::WHITE);
    }

    fn draw_item(&self, screen: &mut Canvas, item: &MenuItem, idx: usize) {
        let hov = self.hovered == Some(idx);
        let ix = self.x + LEFT_W + 2;
        let iw = self.w - LEFT_W - 4;

        match item.kind {
            ItemKind::Separator => {
                screen.fill_rect(ix, item.y + SEP_H / 2, iw, 1, MENU_SEP.darken(20));
                screen.fill_rect(ix, item.y + SEP_H / 2 + 1, iw, 1, Color::WHITE);
            }

            ItemKind::App(app_idx) => {
                let entry: &AppEntry = &APPS[app_idx];

                if hov {
                    screen.fill_rect_gradient_h(
                        ix,
                        item.y,
                        iw,
                        item.height,
                        MENU_HOVER,
                        MENU_HOVER.lighten(20),
                    );
                    screen.draw_rect(ix, item.y, iw, item.height, SELECTION_BG);
                }

                // Icon placeholder (coloured square)
                let icon_c = icon_color_for(entry.id);
                screen.fill_rect(ix + 4, item.y + 4, 20, 20, icon_c);
                screen.draw_border_raised(ix + 4, item.y + 4, 20, 20);

                // Name + description
                let ty = item.y + (item.height / 2 - GLYPH_H as i32);
                let tc = if hov { SELECTION_BG } else { TEXT_NORMAL };
                screen.draw_text(ix + 28, ty, entry.name, tc);
                screen.draw_text(ix + 28, ty + GLYPH_H as i32 + 1, entry.desc, TEXT_DISABLED);
            }

            ItemKind::Shutdown => {
                self.draw_power_item(
                    screen,
                    item,
                    idx,
                    "Shut Down...",
                    Color::from_rgb(0xCC, 0x30, 0x10),
                );
            }
            ItemKind::Restart => {
                self.draw_power_item(
                    screen,
                    item,
                    idx,
                    "Restart",
                    Color::from_rgb(0x00, 0x60, 0xC0),
                );
            }
        }
    }

    fn draw_power_item(
        &self,
        screen: &mut Canvas,
        item: &MenuItem,
        idx: usize,
        label: &str,
        icon_col: Color,
    ) {
        let hov = self.hovered == Some(idx);
        let ix = self.x + LEFT_W + 2;
        let iw = self.w - LEFT_W - 4;

        if hov {
            screen.fill_rect(ix, item.y, iw, item.height, MENU_HOVER);
            screen.draw_rect(ix, item.y, iw, item.height, SELECTION_BG);
        }

        // Power button circle icon
        let btn_x = ix + 4;
        let btn_y = item.y + (item.height - 18) / 2;
        screen.fill_circle(btn_x + 9, btn_y + 9, 9, icon_col);
        screen.fill_rect(btn_x + 7, btn_y, 4, 8, icon_col.darken(60));
        screen.fill_rect(btn_x + 7, btn_y, 4, 7, Color::WHITE);

        let ty = item.y + (item.height - GLYPH_H as i32) / 2;
        let tc = if hov { SELECTION_BG } else { TEXT_NORMAL };
        screen.draw_text(ix + 28, ty, label, tc);
    }

    // ── Input ─────────────────────────────────────────────────────────────────

    pub fn handle_hover(&mut self, mx: i32, my: i32) {
        if !self.open {
            return;
        }
        self.hovered = None;
        if mx < self.x + LEFT_W || mx >= self.x + self.w {
            return;
        }
        for (idx, item) in self.items.iter().enumerate() {
            if my >= item.y && my < item.y + item.height {
                if !matches!(item.kind, ItemKind::Separator) {
                    self.hovered = Some(idx);
                }
                break;
            }
        }
    }

    pub fn handle_click(&mut self, mx: i32, my: i32) -> MenuAction {
        if !self.open {
            return MenuAction::None;
        }

        // Click outside bounds → dismiss
        if !self.bounds_contain(mx, my) {
            self.close();
            return MenuAction::Dismiss;
        }

        // Click in left strip → no action
        if mx < self.x + LEFT_W {
            return MenuAction::None;
        }

        for item in &self.items {
            if my >= item.y && my < item.y + item.height {
                let action = match item.kind {
                    ItemKind::App(i) => MenuAction::LaunchApp(APPS[i].id),
                    ItemKind::Shutdown => MenuAction::Shutdown,
                    ItemKind::Restart => MenuAction::Restart,
                    ItemKind::Separator => MenuAction::None,
                };
                self.close();
                return action;
            }
        }
        MenuAction::None
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn build_items(menu_y: i32) -> Vec<MenuItem> {
    let mut items = Vec::new();
    let mut y = menu_y + HEADER_H + 2;

    for i in 0..APPS.len() {
        items.push(MenuItem {
            kind: ItemKind::App(i),
            y,
            height: ITEM_H,
        });
        y += ITEM_H;
    }

    // Separator
    items.push(MenuItem {
        kind: ItemKind::Separator,
        y,
        height: SEP_H,
    });
    y += SEP_H;

    // Power items sit in the footer area
    items.push(MenuItem {
        kind: ItemKind::Shutdown,
        y,
        height: ITEM_H,
    });
    y += ITEM_H;
    items.push(MenuItem {
        kind: ItemKind::Restart,
        y,
        height: ITEM_H,
    });

    items
}

fn icon_color_for(id: AppId) -> Color {
    match id {
        AppId::TicTacToe => Color::from_rgb(0x20, 0x60, 0xE0),
        AppId::Chess => Color::from_rgb(0xA0, 0x58, 0x08),
    }
}
