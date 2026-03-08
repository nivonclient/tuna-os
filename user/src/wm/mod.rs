// user/src/wm/mod.rs

extern crate alloc;
use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::apps::App;
use crate::gfx::canvas::Canvas;
use crate::theme::*;
use compositor::Compositor;
pub use window::{rect_hit, DragKind, WinState, Window, WindowId};

pub mod compositor;
pub mod window;

#[derive(Clone)]
pub enum WmEvent {
    Closed(WindowId),
    Focused(WindowId),
    ContentClick { id: WindowId, x: i32, y: i32 },
}

pub struct WindowManager {
    windows: Vec<Window>,
    next_id: WindowId,
    screen_w: i32,
    screen_h: i32,
    drag_id: Option<WindowId>,
    drag_kind: DragKind,
    drag_ox: i32,
    drag_oy: i32,
}

impl WindowManager {
    pub fn new(sw: usize, sh: usize) -> Self {
        Self {
            windows: Vec::new(),
            next_id: 1,
            screen_w: sw as i32,
            screen_h: sh as i32,
            drag_id: None,
            drag_kind: DragKind::None,
            drag_ox: 0,
            drag_oy: 0,
        }
    }

    pub fn open(&mut self, app: Box<dyn App>) -> WindowId {
        let id = self.next_id;
        self.next_id += 1;
        let offset = ((self.windows.len() % 8) as i32) * 28;
        let x = 60 + offset;
        let y = 40 + offset;
        let mut win = Window::new(id, x, y, app);
        win.focused = true;
        for w in &mut self.windows {
            w.focused = false;
        }
        self.windows.push(win);
        id
    }

    pub fn close(&mut self, id: WindowId) {
        self.windows.retain(|w| w.id != id);
        if self.drag_id == Some(id) {
            self.drag_id = None;
            self.drag_kind = DragKind::None;
        }
        if let Some(w) = self
            .windows
            .iter_mut()
            .rev()
            .find(|w| w.state == WinState::Normal)
        {
            w.focused = true;
        }
    }

    pub fn get_surface(&mut self, id: WindowId) -> Option<&mut Canvas> {
        self.windows
            .iter_mut()
            .find(|w| w.id == id)
            .map(|w| &mut w.surface)
    }

    pub fn is_visible(&self, id: WindowId) -> bool {
        self.windows
            .iter()
            .find(|w| w.id == id)
            .map(|w| w.state != WinState::Minimised)
            .unwrap_or(false)
    }

    pub fn exists(&self, id: WindowId) -> bool {
        self.windows.iter().any(|w| w.id == id)
    }

    fn focus_and_raise(&mut self, id: WindowId) {
        for w in &mut self.windows {
            w.focused = w.id == id;
        }
        if let Some(pos) = self.windows.iter().position(|w| w.id == id) {
            let win = self.windows.remove(pos);
            self.windows.push(win);
        }
    }

    pub fn focused_id(&self) -> Option<WindowId> {
        self.windows.iter().rev().find(|w| w.focused).map(|w| w.id)
    }

    pub fn restore(&mut self, id: WindowId) {
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.state = WinState::Normal;
        }
        self.focus_and_raise(id);
    }

    pub fn taskbar_entries(&self) -> impl Iterator<Item = (WindowId, &str, WinState)> {
        self.windows
            .iter()
            .map(|w| (w.id, w.title.as_str(), w.state))
    }

    pub fn handle_press(&mut self, mx: i32, my: i32) -> Vec<WmEvent> {
        let mut events = Vec::new();

        // Hit-test all visible (non-minimised) windows, top-most first.
        // Previously this filtered to WinState::Normal only, which made
        // maximised windows completely unresponsive to every click — you
        // couldn't close, restore, or interact with them at all.
        let hit_id = self
            .windows
            .iter()
            .rev()
            .filter(|w| w.state != WinState::Minimised)
            .find(|w| w.hit_test(mx, my))
            .map(|w| w.id);

        let id = match hit_id {
            Some(id) => id,
            None => return events,
        };

        // Close — works for any visible state.
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            if rect_hit(mx, my, win.close_btn_rect()) {
                self.close(id);
                events.push(WmEvent::Closed(id));
                return events;
            }
        }

        // Maximise / restore button — works for any visible state.
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            if rect_hit(mx, my, win.max_btn_rect()) {
                let state = win.state;
                let pre = win.pre_max;
                let sw = self.screen_w;
                let sh = self.screen_h;
                if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
                    match state {
                        WinState::Maximised => {
                            win.x = pre.0;
                            win.y = pre.1;
                            win.resize(pre.2, pre.3);
                            win.state = WinState::Normal;
                        }
                        _ => {
                            win.pre_max = (win.x, win.y, win.w, win.h);
                            win.x = 0;
                            win.y = 0;
                            win.resize(sw - 2 * BORDER_W, sh - TASKBAR_H - TITLE_H - 2 * BORDER_W);
                            win.state = WinState::Maximised;
                        }
                    }
                }
                self.focus_and_raise(id);
                events.push(WmEvent::Focused(id));
                return events;
            }
        }

        // Minimise button — works for any visible state.
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            if rect_hit(mx, my, win.min_btn_rect()) {
                if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
                    win.state = WinState::Minimised;
                    win.focused = false;
                }
                if let Some(w) = self
                    .windows
                    .iter_mut()
                    .rev()
                    .find(|w| w.state == WinState::Normal)
                {
                    w.focused = true;
                }
                return events;
            }
        }

        // For maximised windows: chrome buttons are handled above; anything
        // else on the title bar restores the window so the user can then drag
        // it. Resize edges and content clicks are skipped for maximised state.
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            if win.state == WinState::Maximised && win.title_bar_hit(mx, my) {
                let pre = win.pre_max;
                let sw = self.screen_w;
                if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
                    win.x = pre.0;
                    win.y = pre.1;
                    win.resize(pre.2, pre.3);
                    win.state = WinState::Normal;
                    // Clamp restored position to visible area.
                    win.x = win.x.clamp(-(win.w / 2), sw - 16);
                }
                // After restoring, immediately begin a move drag from the
                // current mouse position so the window follows the cursor.
                if let Some(win) = self.windows.iter().find(|w| w.id == id) {
                    self.drag_id = Some(id);
                    self.drag_kind = DragKind::Move;
                    self.drag_ox = mx - win.x;
                    self.drag_oy = my - win.y;
                }
                self.focus_and_raise(id);
                events.push(WmEvent::Focused(id));
                return events;
            }
        }

        // Resize edge — only for Normal windows.
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            if win.state == WinState::Normal {
                let kind = win.resize_kind(mx, my);
                if kind != DragKind::None {
                    self.drag_id = Some(id);
                    self.drag_kind = kind;
                    self.drag_ox = mx - win.x;
                    self.drag_oy = my - win.y;
                    self.focus_and_raise(id);
                    events.push(WmEvent::Focused(id));
                    return events;
                }
            }
        }

        // Title bar drag — only for Normal windows (Maximised handled above).
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            if win.state == WinState::Normal && win.title_bar_hit(mx, my) {
                self.drag_id = Some(id);
                self.drag_kind = DragKind::Move;
                self.drag_ox = mx - win.x;
                self.drag_oy = my - win.y;
                self.focus_and_raise(id);
                events.push(WmEvent::Focused(id));
                return events;
            }
        }

        // Content click.
        {
            let win = self.windows.iter().find(|w| w.id == id).unwrap();
            let (co_x, co_y) = win.content_origin();
            self.focus_and_raise(id);
            events.push(WmEvent::Focused(id));
            events.push(WmEvent::ContentClick {
                id,
                x: mx - co_x,
                y: my - co_y,
            });
        }

        events
    }

    pub fn handle_release(&mut self, _mx: i32, _my: i32) {
        self.drag_id = None;
        self.drag_kind = DragKind::None;
    }

    pub fn handle_move(&mut self, mx: i32, my: i32) {
        let id = match self.drag_id {
            Some(id) => id,
            None => return,
        };
        let kind = self.drag_kind;
        let ox = self.drag_ox;
        let oy = self.drag_oy;
        let sw = self.screen_w;
        let sh = self.screen_h;

        if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
            match kind {
                DragKind::Move => {
                    win.x = (mx - ox).clamp(-(win.w / 2), sw - 16);
                    win.y = (my - oy).clamp(0, sh - TASKBAR_H - TITLE_H - 2);
                }
                DragKind::ResizeRight => {
                    let nw = (mx - win.x - 2 * BORDER_W).max(window::MIN_W);
                    win.resize(nw, win.h);
                }
                DragKind::ResizeBottom => {
                    let nh = (my - win.y - 2 * BORDER_W - TITLE_H).max(window::MIN_H);
                    win.resize(win.w, nh);
                }
                DragKind::ResizeCorner => {
                    let nw = (mx - win.x - 2 * BORDER_W).max(window::MIN_W);
                    let nh = (my - win.y - 2 * BORDER_W - TITLE_H).max(window::MIN_H);
                    win.resize(nw, nh);
                }
                DragKind::None => {}
            }
        }
    }

    pub fn tick_and_composite(&mut self, screen: &mut Canvas) {
        for win in &mut self.windows {
            if win.state == WinState::Minimised {
                continue;
            }
            if win.app.is_dirty() {
                win.app.on_draw(&mut win.surface);
                win.app.mark_clean();
            }
        }
        for win in &self.windows {
            if win.state == WinState::Minimised {
                continue;
            }
            Compositor::render(screen, win);
        }
    }

    pub fn dispatch_content_click(&mut self, id: WindowId, x: i32, y: i32) {
        if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
            win.app.on_click(x, y);
        }
    }

    pub fn dispatch_key(&mut self, sc: u8, ch: Option<char>) {
        if let Some(id) = self.focused_id() {
            if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
                win.app.on_key(sc, ch);
            }
        }
    }
}
