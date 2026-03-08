// user/src/apps/tictactoe.rs — 2-player local Tic-Tac-Toe.

extern crate alloc;
use alloc::string::{String, ToString};

use super::App;
use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;
use crate::theme;

const CELL: i32 = 90;
const GRID_X: i32 = 15;
const GRID_Y: i32 = 15;
const BTN_Y: i32 = GRID_Y + CELL * 3 + 14;

#[derive(Copy, Clone, PartialEq)]
enum Player {
    X,
    O,
}

impl Player {
    fn color(self) -> Color {
        match self {
            Player::X => Color::from_rgb(0x1C, 0x52, 0xCC),
            Player::O => Color::from_rgb(0xCC, 0x28, 0x18),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Player::X => "X",
            Player::O => "O",
        }
    }
    fn next(self) -> Player {
        match self {
            Player::X => Player::O,
            Player::O => Player::X,
        }
    }
}

#[derive(PartialEq)]
enum GameState {
    Playing,
    Won(Player),
    Draw,
}

pub struct TicTacToe {
    board: [Option<Player>; 9],
    turn: Player,
    state: GameState,
    dirty: bool,
    win_line: Option<(usize, usize)>, // start and end cell indices of winning line
}

impl TicTacToe {
    pub fn new() -> Self {
        Self {
            board: [None; 9],
            turn: Player::X,
            state: GameState::Playing,
            dirty: true,
            win_line: None,
        }
    }

    fn reset(&mut self) {
        self.board = [None; 9];
        self.turn = Player::X;
        self.state = GameState::Playing;
        self.win_line = None;
        self.dirty = true;
    }

    fn check_win(&self) -> Option<(Player, usize, usize)> {
        const LINES: [(usize, usize, usize); 8] = [
            (0, 1, 2),
            (3, 4, 5),
            (6, 7, 8), // rows
            (0, 3, 6),
            (1, 4, 7),
            (2, 5, 8), // cols
            (0, 4, 8),
            (2, 4, 6), // diags
        ];
        for (a, b, c) in LINES {
            if let (Some(p), Some(q), Some(r)) = (self.board[a], self.board[b], self.board[c]) {
                if p == q && q == r {
                    return Some((p, a, c));
                }
            }
        }
        None
    }

    fn play(&mut self, cell: usize) {
        if cell >= 9 || self.board[cell].is_some() {
            return;
        }
        if self.state != GameState::Playing {
            return;
        }
        self.board[cell] = Some(self.turn);
        self.dirty = true;
        if let Some((winner, start, end)) = self.check_win() {
            self.state = GameState::Won(winner);
            self.win_line = Some((start, end));
        } else if self.board.iter().all(|c| c.is_some()) {
            self.state = GameState::Draw;
        } else {
            self.turn = self.turn.next();
        }
    }

    fn cell_at(&self, x: i32, y: i32) -> Option<usize> {
        let lx = x - GRID_X;
        let ly = y - GRID_Y;
        if lx < 0 || ly < 0 || lx >= CELL * 3 || ly >= CELL * 3 {
            return None;
        }
        Some((ly / CELL) as usize * 3 + (lx / CELL) as usize)
    }

    fn draw_board(&self, canvas: &mut Canvas) {
        let bg = Color::from_rgb(0xF4, 0xF4, 0xF4);
        canvas.fill_rect(GRID_X, GRID_Y, CELL * 3, CELL * 3, bg);

        let grid_c = Color::from_rgb(0x50, 0x60, 0x80);
        // Vertical grid lines
        for i in 1..3i32 {
            canvas.fill_rect(GRID_X + i * CELL - 2, GRID_Y, 4, CELL * 3, grid_c);
        }
        // Horizontal grid lines
        for i in 1..3i32 {
            canvas.fill_rect(GRID_X, GRID_Y + i * CELL - 2, CELL * 3, 4, grid_c);
        }
        // Board border
        canvas.draw_border_sunken(GRID_X - 2, GRID_Y - 2, CELL * 3 + 4, CELL * 3 + 4);

        // Pieces
        for cell in 0..9usize {
            let cx = GRID_X + (cell % 3) as i32 * CELL + CELL / 2;
            let cy = GRID_Y + (cell / 3) as i32 * CELL + CELL / 2;
            if let Some(p) = self.board[cell] {
                self.draw_piece(canvas, cx, cy, p);
            }
        }

        // Winning line
        if let Some((start, end)) = self.win_line {
            let (ax, ay) = cell_centre(start);
            let (bx, by) = cell_centre(end);
            for t in 0..=40i32 {
                let px = ax + (bx - ax) * t / 40;
                let py = ay + (by - ay) * t / 40;
                canvas.fill_circle(px, py, 4, Color::from_argb(180, 0xFF, 0xDD, 0x00));
            }
        }
    }

    fn draw_piece(&self, canvas: &mut Canvas, cx: i32, cy: i32, p: Player) {
        let c = p.color();
        match p {
            Player::X => {
                let r = CELL / 2 - 14;
                canvas.draw_line(cx - r, cy - r, cx + r, cy + r, c);
                canvas.draw_line(cx - r + 1, cy - r, cx + r, cy + r - 1, c);
                canvas.draw_line(cx - r, cy - r + 1, cx + r - 1, cy + r, c);
                canvas.draw_line(cx + r, cy - r, cx - r, cy + r, c);
                canvas.draw_line(cx + r - 1, cy - r, cx - r, cy + r - 1, c);
                canvas.draw_line(cx + r, cy - r + 1, cx - r + 1, cy + r, c);
            }
            Player::O => {
                let r = CELL / 2 - 14;
                // Draw thick circle (ring)
                for d in -3..=3i32 {
                    for angle in 0..360usize {
                        let rad = angle as f32 * 3.14159 / 180.0;
                        let (sin, cos) = approx_sincos(rad);
                        let px = cx + ((r + d) as f32 * cos) as i32;
                        let py = cy + ((r + d) as f32 * sin) as i32;
                        canvas.set_pixel(px, py, c);
                    }
                }
            }
        }
    }

    fn status_text(&self) -> String {
        match &self.state {
            GameState::Playing => {
                let mut s = String::from("Turn: ");
                s.push_str(self.turn.label());
                s
            }
            GameState::Won(p) => {
                let mut s = String::from("Player ");
                s.push_str(p.label());
                s.push_str(" wins!");
                s
            }
            GameState::Draw => "It's a draw!".to_string(),
        }
    }
}

fn cell_centre(cell: usize) -> (i32, i32) {
    let col = (cell % 3) as i32;
    let row = (cell / 3) as i32;
    (
        GRID_X + col * CELL + CELL / 2,
        GRID_Y + row * CELL + CELL / 2,
    )
}

fn approx_sincos(r: f32) -> (f32, f32) {
    // Taylor approximation good enough for drawing circles
    let s = r - r * r * r / 6.0 + r * r * r * r * r / 120.0;
    let c = 1.0 - r * r / 2.0 + r * r * r * r / 24.0;
    (s, c)
}

impl App for TicTacToe {
    fn title(&self) -> &str {
        "Tic-Tac-Toe"
    }
    fn preferred_size(&self) -> (i32, i32) {
        (300, 370)
    }
    fn is_dirty(&self) -> bool {
        self.dirty
    }
    fn mark_clean(&mut self) {
        self.dirty = false;
    }

    fn on_draw(&mut self, canvas: &mut Canvas) {
        let bg = Color::from_rgb(0xEC, 0xEC, 0xEC);
        canvas.clear(bg);

        // Title
        let title_c = Color::from_rgb(0x0A, 0x24, 0x6A);
        canvas.draw_text(GRID_X, 3, "Tic-Tac-Toe", title_c);

        self.draw_board(canvas);

        // Status bar
        let status = self.status_text();
        let st_y = BTN_Y - 18;
        let st_c = match &self.state {
            GameState::Won(p) => p.color(),
            GameState::Draw => Color::from_rgb(0x60, 0x60, 0x60),
            GameState::Playing => Color::from_rgb(0x00, 0x00, 0x00),
        };
        canvas.draw_text(GRID_X, st_y, &status.as_str(), st_c);

        // New Game button
        let btn_x = GRID_X;
        let btn_w = 110;
        let btn_h = 26;
        canvas.fill_rect(
            btn_x,
            BTN_Y,
            btn_w,
            btn_h,
            Color::from_rgb(0xD4, 0xD0, 0xC8),
        );
        canvas.draw_border_raised(btn_x, BTN_Y, btn_w, btn_h);
        canvas.draw_text(btn_x + 12, BTN_Y + 9, "New Game", Color::from_rgb(0, 0, 0));
    }

    fn on_click(&mut self, x: i32, y: i32) {
        // New Game button
        if crate::theme::in_rect(x, y, GRID_X, BTN_Y, 110, 26) {
            self.reset();
            return;
        }
        if let Some(cell) = self.cell_at(x, y) {
            self.play(cell);
        }
    }

    fn on_key(&mut self, _sc: u8, _ch: Option<char>) {}
}
