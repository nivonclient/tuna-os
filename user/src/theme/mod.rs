// user/src/theme/mod.rs — Windows XP-inspired modernised colour palette and metrics.

use crate::gfx::color::Color;

// ── Desktop ──────────────────────────────────────────────────────────────────
pub const DESKTOP_SKY_TOP: Color = Color::from_rgb(0x18, 0x78, 0xD4);
pub const DESKTOP_SKY_BTM: Color = Color::from_rgb(0x4E, 0xA8, 0xE0);
pub const DESKTOP_GRASS_TOP: Color = Color::from_rgb(0x2A, 0x8C, 0x2A);
pub const DESKTOP_GRASS_BTM: Color = Color::from_rgb(0x44, 0xB8, 0x44);

// ── Taskbar ──────────────────────────────────────────────────────────────────
pub const TASKBAR_TOP: Color = Color::from_rgb(0x1D, 0x6A, 0xCC);
pub const TASKBAR_BOTTOM: Color = Color::from_rgb(0x0D, 0x3E, 0xA4);
pub const TASKBAR_SHINE: Color = Color::from_rgb(0x3A, 0x90, 0xE0); // 1px highlight line
pub const TASKBAR_BORDER_TOP: Color = Color::from_rgb(0x06, 0x2C, 0x80);
pub const TASKBAR_H: i32 = 40;

// ── Start button ─────────────────────────────────────────────────────────────
pub const START_TOP: Color = Color::from_rgb(0x5E, 0xC2, 0x5E);
pub const START_MID: Color = Color::from_rgb(0x3C, 0x9A, 0x3C);
pub const START_BOTTOM: Color = Color::from_rgb(0x22, 0x74, 0x22);
pub const START_HOVER: Color = Color::from_rgb(0x74, 0xD8, 0x74);
pub const START_PRESS: Color = Color::from_rgb(0x1A, 0x60, 0x1A);
pub const START_TEXT: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
pub const START_W: i32 = 70;

// ── Window chrome (active) ────────────────────────────────────────────────────
pub const TITLE_ACT_L: Color = Color::from_rgb(0x0A, 0x24, 0x6A);
pub const TITLE_ACT_R: Color = Color::from_rgb(0x3A, 0x6E, 0xA8);
pub const TITLE_ACT_STRIPE: Color = Color::from_rgb(0x68, 0xA8, 0xE8); // shine stripe
pub const TITLE_TEXT_ACT: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);

// Window chrome (inactive)
pub const TITLE_INA_L: Color = Color::from_rgb(0x72, 0x80, 0xA0);
pub const TITLE_INA_R: Color = Color::from_rgb(0x9E, 0xA8, 0xC0);
pub const TITLE_TEXT_INA: Color = Color::from_rgb(0xD0, 0xD8, 0xF0);

pub const WIN_BORDER_ACT: Color = Color::from_rgb(0x0A, 0x24, 0x6A);
pub const WIN_BORDER_INA: Color = Color::from_rgb(0x72, 0x80, 0xA0);

// Close button
pub const CLOSE_NORMAL: Color = Color::from_rgb(0xC0, 0x30, 0x18);
pub const CLOSE_HOVER: Color = Color::from_rgb(0xE8, 0x4E, 0x2C);
pub const CLOSE_PRESS: Color = Color::from_rgb(0x80, 0x10, 0x00);
// Max / min buttons
pub const CHROME_NORMAL: Color = Color::from_rgb(0x28, 0x5C, 0xA4);
pub const CHROME_HOVER: Color = Color::from_rgb(0x40, 0x80, 0xCC);
pub const CHROME_PRESS: Color = Color::from_rgb(0x16, 0x3A, 0x70);

// ── Window body ───────────────────────────────────────────────────────────────
pub const WIN_BODY: Color = Color::from_rgb(0xEC, 0xEC, 0xEC);
pub const WIN_MENU_BG: Color = Color::from_rgb(0xD4, 0xD0, 0xC8);

// ── Window metrics ────────────────────────────────────────────────────────────
pub const TITLE_H: i32 = 26; // title bar height
pub const BORDER_W: i32 = 3; // outer border thickness
pub const CHROME_BTN_W: i32 = 24; // width of each chrome button
pub const CHROME_BTN_H: i32 = 20; // height of each chrome button

// ── General UI ────────────────────────────────────────────────────────────────
pub const TEXT_NORMAL: Color = Color::from_rgb(0x00, 0x00, 0x00);
pub const TEXT_DISABLED: Color = Color::from_rgb(0x80, 0x80, 0x80);
pub const TEXT_LINK: Color = Color::from_rgb(0x00, 0x00, 0xCC);
pub const SELECTION_BG: Color = Color::from_rgb(0x31, 0x6A, 0xC5);
pub const SELECTION_FG: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);

// ── Start menu ────────────────────────────────────────────────────────────────
pub const MENU_BG: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
pub const MENU_PANEL_L: Color = Color::from_rgb(0x0A, 0x24, 0x6A);
pub const MENU_PANEL_R: Color = Color::from_rgb(0x3A, 0x6E, 0xA8);
pub const MENU_SEP: Color = Color::from_rgb(0xC0, 0xC0, 0xC0);
pub const MENU_HOVER: Color = Color::from_rgb(0xC1, 0xD2, 0xEE);
pub const MENU_TEXT: Color = Color::from_rgb(0x00, 0x00, 0x00);
pub const MENU_TEXT_PANEL: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
pub const MENU_W: i32 = 240;

// ── Taskbar button ────────────────────────────────────────────────────────────
pub const TBTN_NORMAL: Color = Color::from_rgb(0x26, 0x72, 0xD8);
pub const TBTN_ACTIVE: Color = Color::from_rgb(0x12, 0x48, 0xA8); // focused window
pub const TBTN_HOVER: Color = Color::from_rgb(0x40, 0x90, 0xF0);
pub const TBTN_TEXT: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
pub const TBTN_W: i32 = 140;
pub const TBTN_H: i32 = 28;

// ── System colours ────────────────────────────────────────────────────────────
pub const BTN_FACE: Color = Color::from_rgb(0xD4, 0xD0, 0xC8);
pub const BTN_HI: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
pub const BTN_SHADOW: Color = Color::from_rgb(0x80, 0x80, 0x80);
pub const BTN_TEXT: Color = Color::from_rgb(0x00, 0x00, 0x00);

// ── Desktop icon ─────────────────────────────────────────────────────────────
pub const ICON_LABEL: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
pub const ICON_LABEL_BG: Color = Color::from_argb(120, 0x00, 0x00, 0x80);
pub const ICON_SEL_BG: Color = Color::from_argb(160, 0x31, 0x6A, 0xC5);
pub const ICON_AREA_W: i32 = 72;
pub const ICON_AREA_H: i32 = 76;
pub const ICON_IMG_SIZE: i32 = 48; // rendered icon pixel size

// Helper: is a coord inside a rectangle?
#[inline]
pub fn in_rect(px: i32, py: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    px >= rx && px < rx + rw && py >= ry && py < ry + rh
}
