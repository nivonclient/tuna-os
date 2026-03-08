// user/src/apps/launcher.rs — Application registry and factory.

extern crate alloc;
use alloc::boxed::Box;

use super::chess::Chess;
use super::tictactoe::TicTacToe;
use super::App;

#[derive(Copy, Clone, PartialEq)]
pub enum AppId {
    TicTacToe,
    Chess,
}

pub struct AppEntry {
    pub id: AppId,
    pub name: &'static str,
    pub desc: &'static str,
}

pub static APPS: &[AppEntry] = &[
    AppEntry {
        id: AppId::TicTacToe,
        name: "Tic-Tac-Toe",
        desc: "2-player classic",
    },
    AppEntry {
        id: AppId::Chess,
        name: "Chess",
        desc: "2-player chess",
    },
];

pub fn create_app(id: AppId) -> Box<dyn App> {
    match id {
        AppId::TicTacToe => Box::new(TicTacToe::new()),
        AppId::Chess => Box::new(Chess::new()),
    }
}
