// user/src/ui/taskbar.rs — XP-style gradient taskbar with start button, task buttons, tray.

extern crate alloc;
use alloc::string::String;

use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;
use crate::gfx::font::GLYPH_H;
use crate::theme::*;
use crate::wm::{WinState, WindowId, WindowManager};

// ── Click result ──────────────────────────────────────────────────────────────

pub enum ClickResult {
    None,
    StartButton,
    RestoreWindow(WindowId),
    FocusWindow(WindowId),
}

// ── Taskbar ───────────────────────────────────────────────────────────────────

pub struct Taskbar {
    screen_w: i32,
    screen_h: i32,
    ticks: u64, // incremented every frame (~60/s) for the clock
    start_hovered: bool,
    start_pressed: bool,
}

impl Taskbar {
    pub fn new(sw: i32, sh: i32) -> Self {
        Self {
            screen_w: sw,
            screen_h: sh,
            ticks: 0,
            start_hovered: false,
            start_pressed: false,
        }
    }

    /// Increment tick counter once per rendered frame.
    pub fn tick(&mut self) {
        self.ticks += 1;
    }

    /// Top y-coordinate of the taskbar.
    pub fn y(&self) -> i32 {
        self.screen_h - TASKBAR_H
    }

    // ── Drawing ───────────────────────────────────────────────────────────────

    pub fn draw(&self, screen: &mut Canvas, wm: &WindowManager) {
        let bar_y = self.y();
        let bar_w = self.screen_w;

        // ── Bar background gradient (blue, darker at bottom) ─────────────────
        screen.fill_rect_gradient_v(0, bar_y, bar_w, TASKBAR_H, TASKBAR_TOP, TASKBAR_BOTTOM);

        // ── Top border line (very dark) ───────────────────────────────────────
        screen.fill_rect(0, bar_y, bar_w, 1, TASKBAR_BORDER_TOP);

        // ── Shine line just below border (1px lighter) ────────────────────────
        screen.fill_rect(0, bar_y + 1, bar_w, 1, TASKBAR_SHINE);

        // ── Start button ──────────────────────────────────────────────────────
        self.draw_start_btn(screen, bar_y);

        // ── Window task buttons ───────────────────────────────────────────────
        self.draw_task_buttons(screen, bar_y, wm);

        // ── System tray (right side) ─────────────────────────────────────────
        self.draw_tray(screen, bar_y);
    }

    fn draw_start_btn(&self, screen: &mut Canvas, bar_y: i32) {
        let bx = 4;
        let by = bar_y + 4;
        let bw = START_W;
        let bh = TASKBAR_H - 8;

        // Choose colour state
        let (top, bot) = if self.start_pressed {
            (START_PRESS, START_PRESS.darken(20))
        } else if self.start_hovered {
            (START_HOVER, START_HOVER.darken(60))
        } else {
            (START_TOP, START_BOTTOM)
        };

        // Split into upper/lower halves for the classic XP shine effect
        let mid_col = top.lerp(bot, 128);
        screen.fill_rect_gradient_v(bx, by, bw, bh / 2, top, mid_col);
        screen.fill_rect_gradient_v(bx, by + bh / 2, bw, bh - bh / 2, mid_col, bot);

        // Rounded clip by painting the four corners in the taskbar colour
        let bar_col = TASKBAR_BOTTOM;
        screen.set_pixel(bx, by, bar_col);
        screen.set_pixel(bx + bw - 1, by, bar_col);
        screen.set_pixel(bx, by + bh - 1, bar_col);
        screen.set_pixel(bx + bw - 1, by + bh - 1, bar_col);

        // Raised 3-D border
        screen.draw_border_raised(bx, by, bw, bh);

        // ── Flag icon + "start" label ─────────────────────────────────────────
        //
        // Layout inside the button (bw = START_W = 70):
        //   [2px pad] [12px flag] [4px gap] ["start" text] [2px pad]
        //
        // Previously the code computed fx = tx-2 and drew at fx-12 / fx-6,
        // which pushed both halves of the flag to negative screen coordinates.
        // We now pin the flag to a fixed left-edge offset instead.

        let flag_x = bx + 4; // 4px from button left edge
        let flag_y = by + (bh - 8) / 2; // vertically centred in button

        // 2×2 Windows-flag coloured squares (each 5×4 px)
        screen.fill_rect(flag_x, flag_y, 5, 4, Color::from_rgb(0xFF, 0x00, 0x00)); // red   (top-left)
        screen.fill_rect(flag_x + 6, flag_y, 5, 4, Color::from_rgb(0x00, 0xAA, 0x00)); // green (top-right)
        screen.fill_rect(flag_x, flag_y + 5, 5, 4, Color::from_rgb(0x00, 0x00, 0xFF)); // blue  (btm-left)
        screen.fill_rect(
            flag_x + 6,
            flag_y + 5,
            5,
            4,
            Color::from_rgb(0xFF, 0xCC, 0x00),
        ); // gold  (btm-right)

        // "start" text, placed just right of the flag
        let label = "start";
        let tx = flag_x + 12 + 4; // flag width (12) + 4px gap
        let ty = by + (bh - GLYPH_H as i32) / 2;
        screen.draw_text_shadow(tx, ty, label, START_TEXT);
    }

    fn draw_task_buttons(&self, screen: &mut Canvas, bar_y: i32, wm: &WindowManager) {
        let focused_id = wm.focused_id();
        let mut bx = START_W + 10;
        let by = bar_y + (TASKBAR_H - TBTN_H) / 2;

        for (id, title, state) in wm.taskbar_entries() {
            // Don't draw if off-screen
            if bx + TBTN_W > self.screen_w - 80 {
                break;
            }

            let active = focused_id == Some(id) && state == WinState::Normal;

            let (top_col, bot_col) = if active {
                (TBTN_ACTIVE.darken(10), TBTN_ACTIVE.lighten(10))
            } else {
                (TBTN_NORMAL.lighten(30), TBTN_NORMAL)
            };

            // Button background gradient
            screen.fill_rect_gradient_v(bx, by, TBTN_W, TBTN_H, top_col, bot_col);

            if active {
                screen.draw_border_sunken(bx, by, TBTN_W, TBTN_H);
            } else {
                screen.draw_border_raised(bx, by, TBTN_W, TBTN_H);
            }

            // Minimised indicator: teal underline
            if state == WinState::Minimised {
                screen.fill_rect(
                    bx + 3,
                    by + TBTN_H - 4,
                    TBTN_W - 6,
                    2,
                    Color::from_rgb(0x00, 0xCC, 0xDD),
                );
            }

            // Small icon box (placeholder; real ICOs loaded at runtime)
            let icon_col = app_tint_for_title(title);
            screen.fill_rect(bx + 3, by + 3, 14, 14, icon_col);
            screen.draw_rect(bx + 3, by + 3, 14, 14, icon_col.darken(60));

            // Truncated window title
            let text_start = bx + 20;
            let max_chars = ((TBTN_W - 24) / 8) as usize;
            let label: String = title.chars().take(max_chars).collect();
            let ty = by + (TBTN_H - GLYPH_H as i32) / 2;
            screen.draw_text(text_start, ty, label.as_str(), TBTN_TEXT);

            bx += TBTN_W + 3;
        }
    }

    fn draw_tray(&self, screen: &mut Canvas, bar_y: i32) {
        let tray_w = 70i32;
        let tray_x = self.screen_w - tray_w;

        // Tray background (slightly darker than bar)
        screen.fill_rect_gradient_v(
            tray_x,
            bar_y + 1,
            tray_w,
            TASKBAR_H - 2,
            TASKBAR_BOTTOM,
            TASKBAR_TOP,
        );
        // Left separator lines
        screen.fill_rect(tray_x, bar_y + 4, 1, TASKBAR_H - 8, TASKBAR_BORDER_TOP);
        screen.fill_rect(tray_x + 1, bar_y + 4, 1, TASKBAR_H - 8, TASKBAR_SHINE);

        // Clock: hh:mm derived from tick count (60 ticks ≈ 1 second at 60 fps)
        let total_secs = self.ticks / 60;
        let hours = (total_secs / 3600) % 24;
        let mins = (total_secs / 60) % 60;
        let secs = total_secs % 60;

        let clock = fmt_hms(hours as u8, mins as u8, secs as u8);
        let cw = Canvas::text_width(clock.as_str());
        let cy = bar_y + (TASKBAR_H - GLYPH_H as i32) / 2;
        screen.draw_text(tray_x + (tray_w - cw) / 2, cy, clock.as_str(), Color::WHITE);
    }

    // ── Input ─────────────────────────────────────────────────────────────────

    pub fn handle_hover(&mut self, mx: i32, my: i32) {
        let by = self.y() + 4;
        self.start_hovered = in_rect(mx, my, 4, by, START_W, TASKBAR_H - 8);
    }

    pub fn handle_press(&mut self, mx: i32, my: i32) {
        let by = self.y() + 4;
        self.start_pressed = in_rect(mx, my, 4, by, START_W, TASKBAR_H - 8);
    }

    pub fn handle_release(&mut self) {
        self.start_pressed = false;
    }

    /// Call on a left-click anywhere on screen.
    /// Returns ClickResult describing what was hit.
    pub fn handle_click(&self, mx: i32, my: i32, wm: &WindowManager) -> ClickResult {
        let bar_y = self.y();
        if my < bar_y {
            return ClickResult::None;
        }

        // Start button
        let by = bar_y + 4;
        if in_rect(mx, my, 4, by, START_W, TASKBAR_H - 8) {
            return ClickResult::StartButton;
        }

        // Task buttons
        let focused_id = wm.focused_id();
        let mut bx = START_W + 10;
        let tby = bar_y + (TASKBAR_H - TBTN_H) / 2;

        for (id, _, state) in wm.taskbar_entries() {
            if bx + TBTN_W > self.screen_w - 80 {
                break;
            }
            if in_rect(mx, my, bx, tby, TBTN_W, TBTN_H) {
                return if state == WinState::Minimised {
                    ClickResult::RestoreWindow(id)
                } else if focused_id == Some(id) {
                    // Click focused button → caller/WM handles minimise toggle
                    ClickResult::RestoreWindow(id)
                } else {
                    ClickResult::FocusWindow(id)
                };
            }
            bx += TBTN_W + 3;
        }

        ClickResult::None
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn in_rect(px: i32, py: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    px >= rx && px < rx + rw && py >= ry && py < ry + rh
}

/// Format tick-based time as hh:mm (no RTC driver → starts at 00:00 on boot).
fn fmt_hms(h: u8, m: u8, _s: u8) -> String {
    let mut s = String::new();
    push_d2(&mut s, h);
    s.push(':');
    push_d2(&mut s, m);
    s
}

fn push_d2(s: &mut String, v: u8) {
    s.push(char::from_digit((v / 10) as u32, 10).unwrap_or('0'));
    s.push(char::from_digit((v % 10) as u32, 10).unwrap_or('0'));
}

/// Pick a tray icon colour based on window title for visual differentiation.
fn app_tint_for_title(title: &str) -> Color {
    let mut h: u32 = 0x811C_9DC5;
    for b in title.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    Color::from_rgb(
        ((h >> 16) & 0xFF) as u8 | 0x40,
        ((h >> 8) & 0xFF) as u8 | 0x40,
        (h & 0xFF) as u8 | 0x40,
    )
}
