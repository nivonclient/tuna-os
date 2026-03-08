// user/src/apps/mod.rs

pub mod chess;
pub mod launcher;
pub mod tictactoe;

use crate::gfx::canvas::Canvas;

pub trait App {
    fn title(&self) -> &str;
    fn preferred_size(&self) -> (i32, i32);
    fn on_draw(&mut self, canvas: &mut Canvas);
    fn on_click(&mut self, x: i32, y: i32);
    fn on_key(&mut self, scancode: u8, ch: Option<char>);
    fn on_resize(&mut self, w: i32, h: i32) {
        let _ = (w, h);
    }
    fn is_dirty(&self) -> bool;
    fn mark_clean(&mut self);
}
