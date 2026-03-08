// user/src/wm/window.rs

extern crate alloc;
use alloc::boxed::Box;
use alloc::string::String;

use crate::apps::App;
use crate::gfx::canvas::Canvas;
use crate::theme::*;

pub type WindowId = usize;

pub const MIN_W: i32 = 160;
pub const MIN_H: i32 = 80;
pub const RESIZE_ZONE: i32 = 6;

#[derive(Copy, Clone, PartialEq)]
pub enum WinState {
    Normal,
    Minimised,
    Maximised,
}

#[derive(Copy, Clone, PartialEq)]
pub enum DragKind {
    None,
    Move,
    ResizeRight,
    ResizeBottom,
    ResizeCorner,
}

pub struct Window {
    pub id: WindowId,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub pre_max: (i32, i32, i32, i32),
    pub state: WinState,
    pub focused: bool,
    pub surface: Canvas,
    pub app: Box<dyn App>,
}

impl Window {
    pub fn new(id: WindowId, x: i32, y: i32, app: Box<dyn App>) -> Self {
        let (pw, ph) = app.preferred_size();
        let w = pw.max(MIN_W);
        let h = ph.max(MIN_H);
        let mut surface = Canvas::new(w as usize, h as usize);
        surface.clear(WIN_BODY);
        let title = String::from(app.title());
        Self {
            id,
            title,
            x,
            y,
            w,
            h,
            pre_max: (x, y, w, h),
            state: WinState::Normal,
            focused: false,
            surface,
            app,
        }
    }

    pub fn outer(&self) -> (i32, i32, i32, i32) {
        (
            self.x,
            self.y,
            self.w + 2 * BORDER_W,
            self.h + TITLE_H + 2 * BORDER_W,
        )
    }

    pub fn content_origin(&self) -> (i32, i32) {
        (self.x + BORDER_W, self.y + BORDER_W + TITLE_H)
    }

    pub fn hit_test(&self, px: i32, py: i32) -> bool {
        let (ox, oy, ow, oh) = self.outer();
        px >= ox && px < ox + ow && py >= oy && py < oy + oh
    }

    pub fn title_bar_hit(&self, px: i32, py: i32) -> bool {
        let (ox, oy, ow, _) = self.outer();
        px >= ox + BORDER_W
            && px < ox + ow - BORDER_W - 3 * CHROME_BTN_W
            && py >= oy + BORDER_W
            && py < oy + BORDER_W + TITLE_H
    }

    pub fn close_btn_rect(&self) -> (i32, i32, i32, i32) {
        let (ox, oy, ow, _) = self.outer();
        (
            ox + ow - BORDER_W - CHROME_BTN_W,
            oy + BORDER_W + (TITLE_H - CHROME_BTN_H) / 2,
            CHROME_BTN_W,
            CHROME_BTN_H,
        )
    }

    pub fn max_btn_rect(&self) -> (i32, i32, i32, i32) {
        let (ox, oy, ow, _) = self.outer();
        (
            ox + ow - BORDER_W - 2 * CHROME_BTN_W,
            oy + BORDER_W + (TITLE_H - CHROME_BTN_H) / 2,
            CHROME_BTN_W,
            CHROME_BTN_H,
        )
    }

    pub fn min_btn_rect(&self) -> (i32, i32, i32, i32) {
        let (ox, oy, ow, _) = self.outer();
        (
            ox + ow - BORDER_W - 3 * CHROME_BTN_W,
            oy + BORDER_W + (TITLE_H - CHROME_BTN_H) / 2,
            CHROME_BTN_W,
            CHROME_BTN_H,
        )
    }

    pub fn resize_kind(&self, px: i32, py: i32) -> DragKind {
        let (ox, oy, ow, oh) = self.outer();
        let on_r = px >= ox + ow - RESIZE_ZONE && px < ox + ow;
        let on_b = py >= oy + oh - RESIZE_ZONE && py < oy + oh;
        match (on_r, on_b) {
            (true, true) => DragKind::ResizeCorner,
            (true, false) => DragKind::ResizeRight,
            (false, true) => DragKind::ResizeBottom,
            _ => DragKind::None,
        }
    }

    pub fn resize(&mut self, nw: i32, nh: i32) {
        let nw = nw.max(MIN_W);
        let nh = nh.max(MIN_H);
        if nw != self.w || nh != self.h {
            self.w = nw;
            self.h = nh;
            self.surface = Canvas::new(nw as usize, nh as usize);
            self.surface.clear(WIN_BODY);
            self.app.on_resize(nw, nh);
        }
    }
}

pub fn rect_hit(px: i32, py: i32, r: (i32, i32, i32, i32)) -> bool {
    px >= r.0 && px < r.0 + r.2 && py >= r.1 && py < r.1 + r.3
}
