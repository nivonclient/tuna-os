// user/src/apps/chess.rs
// Two-player local chess with full standard rules.
#![allow(unused_macros, dead_code, unused_variables)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;

use super::App;
use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;

// ── Pieces ────────────────────────────────────────────────────────────────────

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Piece {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Side {
    White,
    Black,
}

impl Side {
    fn other(self) -> Side {
        if self == Side::White {
            Side::Black
        } else {
            Side::White
        }
    }
}

#[derive(Copy, Clone)]
pub struct Square(pub Option<(Piece, Side)>);

impl Square {
    fn empty() -> Self {
        Square(None)
    }
    fn piece(p: Piece, s: Side) -> Self {
        Square(Some((p, s)))
    }
}

// ── Board state ───────────────────────────────────────────────────────────────

#[derive(Clone)]
struct CastlingRights {
    wk: bool,
    wq: bool,
    bk: bool,
    bq: bool,
}

#[derive(Clone)]
struct State {
    sq: [[Square; 8]; 8], // [rank][file], rank 0 = white back rank
    turn: Side,
    en_passant: Option<(usize, usize)>, // (rank, file) of ep capture square
    castling: CastlingRights,
    white_king: (usize, usize),
    black_king: (usize, usize),
}

impl State {
    fn start() -> Self {
        let mut sq = [[Square::empty(); 8]; 8];
        // White pieces (rank 0–1)
        sq[0][0] = Square::piece(Piece::Rook, Side::White);
        sq[0][1] = Square::piece(Piece::Knight, Side::White);
        sq[0][2] = Square::piece(Piece::Bishop, Side::White);
        sq[0][3] = Square::piece(Piece::Queen, Side::White);
        sq[0][4] = Square::piece(Piece::King, Side::White);
        sq[0][5] = Square::piece(Piece::Bishop, Side::White);
        sq[0][6] = Square::piece(Piece::Knight, Side::White);
        sq[0][7] = Square::piece(Piece::Rook, Side::White);
        for f in 0..8 {
            sq[1][f] = Square::piece(Piece::Pawn, Side::White);
        }
        // Black pieces (rank 6–7)
        for f in 0..8 {
            sq[6][f] = Square::piece(Piece::Pawn, Side::Black);
        }
        sq[7][0] = Square::piece(Piece::Rook, Side::Black);
        sq[7][1] = Square::piece(Piece::Knight, Side::Black);
        sq[7][2] = Square::piece(Piece::Bishop, Side::Black);
        sq[7][3] = Square::piece(Piece::Queen, Side::Black);
        sq[7][4] = Square::piece(Piece::King, Side::Black);
        sq[7][5] = Square::piece(Piece::Bishop, Side::Black);
        sq[7][6] = Square::piece(Piece::Knight, Side::Black);
        sq[7][7] = Square::piece(Piece::Rook, Side::Black);
        Self {
            sq,
            turn: Side::White,
            en_passant: None,
            castling: CastlingRights {
                wk: true,
                wq: true,
                bk: true,
                bq: true,
            },
            white_king: (0, 4),
            black_king: (7, 4),
        }
    }

    fn king_pos(&self, s: Side) -> (usize, usize) {
        if s == Side::White {
            self.white_king
        } else {
            self.black_king
        }
    }

    fn is_attacked(&self, rank: usize, file: usize, by: Side) -> bool {
        // Check all opponent piece types
        // Knights
        for &(dr, df) in &[
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ] {
            let (r2, f2) = (rank as i32 + dr, file as i32 + df);
            if in_bounds(r2, f2) {
                if let Some((Piece::Knight, s)) = self.sq[r2 as usize][f2 as usize].0 {
                    if s == by {
                        return true;
                    }
                }
            }
        }
        // King
        for &(dr, df) in &[
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ] {
            let (r2, f2) = (rank as i32 + dr, file as i32 + df);
            if in_bounds(r2, f2) {
                if let Some((Piece::King, s)) = self.sq[r2 as usize][f2 as usize].0 {
                    if s == by {
                        return true;
                    }
                }
            }
        }
        // Sliding: rook / queen (straight)
        for &(dr, df) in &[(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (mut r2, mut f2) = (rank as i32 + dr, file as i32 + df);
            while in_bounds(r2, f2) {
                if let Some((p, s)) = self.sq[r2 as usize][f2 as usize].0 {
                    if s == by && (p == Piece::Rook || p == Piece::Queen) {
                        return true;
                    }
                    break;
                }
                r2 += dr;
                f2 += df;
            }
        }
        // Sliding: bishop / queen (diagonal)
        for &(dr, df) in &[(-1, -1), (-1, 1), (1, -1), (1, 1)] {
            let (mut r2, mut f2) = (rank as i32 + dr, file as i32 + df);
            while in_bounds(r2, f2) {
                if let Some((p, s)) = self.sq[r2 as usize][f2 as usize].0 {
                    if s == by && (p == Piece::Bishop || p == Piece::Queen) {
                        return true;
                    }
                    break;
                }
                r2 += dr;
                f2 += df;
            }
        }
        // Pawns
        let pawn_dir: i32 = if by == Side::White { 1 } else { -1 };
        for &df in &[-1i32, 1] {
            let (r2, f2) = (rank as i32 - pawn_dir, file as i32 + df);
            if in_bounds(r2, f2) {
                if let Some((Piece::Pawn, s)) = self.sq[r2 as usize][f2 as usize].0 {
                    if s == by {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn in_check(&self, s: Side) -> bool {
        let (kr, kf) = self.king_pos(s);
        self.is_attacked(kr, kf, s.other())
    }

    /// Generate pseudo-legal destination squares for piece at (r,f).
    fn pseudo_moves(&self, r: usize, f: usize) -> Vec<(usize, usize)> {
        let mut moves = Vec::new();
        let (piece, side) = match self.sq[r][f].0 {
            Some(x) => x,
            None => return moves,
        };

        macro_rules! push {
            ($r2:expr, $f2:expr) => {{
                let (r2i, f2i) = ($r2 as i32, $f2 as i32);
                if in_bounds(r2i, f2i) {
                    let dest = self.sq[$r2 as usize][$f2 as usize];
                    match dest.0 {
                        None => {
                            moves.push(($r2, $f2));
                            true
                        }
                        Some((_, ds)) if ds != side => {
                            moves.push(($r2, $f2));
                            false
                        }
                        _ => false,
                    }
                } else {
                    false
                }
            }};
        }

        macro_rules! slide {
            ($dr:expr, $df:expr) => {{
                let (mut r2, mut f2) = (r as i32 + $dr, f as i32 + $df);
                while in_bounds(r2, f2) {
                    let dest = self.sq[r2 as usize][f2 as usize];
                    match dest.0 {
                        None => {
                            moves.push((r2 as usize, f2 as usize));
                        }
                        Some((_, ds)) if ds != side => {
                            moves.push((r2 as usize, f2 as usize));
                            break;
                        }
                        _ => break,
                    }
                    r2 += $dr;
                    f2 += $df;
                }
            }};
        }

        match piece {
            Piece::Knight => {
                for &(dr, df) in &[
                    (-2, -1i32),
                    (-2, 1),
                    (-1, -2),
                    (-1, 2),
                    (1, -2),
                    (1, 2),
                    (2, -1),
                    (2, 1),
                ] {
                    let (r2, f2) = (r as i32 + dr, f as i32 + df);
                    if in_bounds(r2, f2) {
                        let dest = self.sq[r2 as usize][f2 as usize];
                        if dest.0.map_or(true, |(_, s)| s != side) {
                            moves.push((r2 as usize, f2 as usize));
                        }
                    }
                }
            }
            Piece::Bishop => {
                slide!(-1, -1);
                slide!(-1, 1);
                slide!(1, -1);
                slide!(1, 1);
            }
            Piece::Rook => {
                slide!(-1, 0);
                slide!(1, 0);
                slide!(0, -1);
                slide!(0, 1);
            }
            Piece::Queen => {
                slide!(-1, -1);
                slide!(-1, 1);
                slide!(1, -1);
                slide!(1, 1);
                slide!(-1, 0);
                slide!(1, 0);
                slide!(0, -1);
                slide!(0, 1);
            }
            Piece::King => {
                for &(dr, df) in &[
                    (-1, -1i32),
                    (-1, 0),
                    (-1, 1),
                    (0, -1),
                    (0, 1),
                    (1, -1),
                    (1, 0),
                    (1, 1),
                ] {
                    let (r2, f2) = (r as i32 + dr, f as i32 + df);
                    if in_bounds(r2, f2) {
                        let dest = self.sq[r2 as usize][f2 as usize];
                        if dest.0.map_or(true, |(_, s)| s != side) {
                            moves.push((r2 as usize, f2 as usize));
                        }
                    }
                }
                // Castling
                let (home_rank, ks, qs) = if side == Side::White {
                    (0, self.castling.wk, self.castling.wq)
                } else {
                    (7, self.castling.bk, self.castling.bq)
                };
                if r == home_rank && f == 4 && !self.in_check(side) {
                    // King-side
                    if ks
                        && self.sq[home_rank][5].0.is_none()
                        && self.sq[home_rank][6].0.is_none()
                        && !self.is_attacked(home_rank, 5, side.other())
                    {
                        moves.push((home_rank, 6));
                    }
                    // Queen-side
                    if qs
                        && self.sq[home_rank][3].0.is_none()
                        && self.sq[home_rank][2].0.is_none()
                        && self.sq[home_rank][1].0.is_none()
                        && !self.is_attacked(home_rank, 3, side.other())
                    {
                        moves.push((home_rank, 2));
                    }
                }
            }
            Piece::Pawn => {
                let dir: i32 = if side == Side::White { 1 } else { -1 };
                let start_rank: usize = if side == Side::White { 1 } else { 6 };
                // Forward
                let r1 = r as i32 + dir;
                if in_bounds(r1, f as i32) && self.sq[r1 as usize][f].0.is_none() {
                    moves.push((r1 as usize, f));
                    // Double push from start
                    let r2 = r as i32 + dir * 2;
                    if r == start_rank
                        && in_bounds(r2, f as i32)
                        && self.sq[r2 as usize][f].0.is_none()
                    {
                        moves.push((r2 as usize, f));
                    }
                }
                // Captures
                for &df in &[-1i32, 1] {
                    let (r2, f2) = (r as i32 + dir, f as i32 + df);
                    if in_bounds(r2, f2) {
                        let dest = self.sq[r2 as usize][f2 as usize];
                        if dest.0.map_or(false, |(_, s)| s != side) {
                            moves.push((r2 as usize, f2 as usize));
                        }
                        // En passant
                        if Some((r2 as usize, f2 as usize)) == self.en_passant {
                            moves.push((r2 as usize, f2 as usize));
                        }
                    }
                }
            }
        }
        moves
    }

    /// Apply a move (r1,f1)→(r2,f2) on a clone and return the new state.
    fn apply_move(&self, r1: usize, f1: usize, r2: usize, f2: usize) -> State {
        let mut next = self.clone();
        next.en_passant = None;
        let (piece, side) = match next.sq[r1][f1].0 {
            Some(x) => x,
            None => return next,
        };

        // En passant capture
        if piece == Piece::Pawn {
            if let Some((epr, epf)) = self.en_passant {
                if r2 == epr && f2 == epf {
                    let cap_rank = if side == Side::White { r2 - 1 } else { r2 + 1 };
                    next.sq[cap_rank][f2] = Square::empty();
                }
            }
        }

        // Castling rook move
        if piece == Piece::King {
            let home = if side == Side::White { 0 } else { 7 };
            if f1 == 4 && f2 == 6 {
                // king-side
                next.sq[home][5] = next.sq[home][7];
                next.sq[home][7] = Square::empty();
            } else if f1 == 4 && f2 == 2 {
                // queen-side
                next.sq[home][3] = next.sq[home][0];
                next.sq[home][0] = Square::empty();
            }
            // Revoke castling rights
            if side == Side::White {
                next.castling.wk = false;
                next.castling.wq = false;
            } else {
                next.castling.bk = false;
                next.castling.bq = false;
            }
        }

        // Rook move revokes castling
        if piece == Piece::Rook {
            if r1 == 0 && f1 == 0 {
                next.castling.wq = false;
            }
            if r1 == 0 && f1 == 7 {
                next.castling.wk = false;
            }
            if r1 == 7 && f1 == 0 {
                next.castling.bq = false;
            }
            if r1 == 7 && f1 == 7 {
                next.castling.bk = false;
            }
        }

        // En passant flag
        if piece == Piece::Pawn && (r2 as i32 - r1 as i32).abs() == 2 {
            let ep_rank = (r1 + r2) / 2;
            next.en_passant = Some((ep_rank, f1));
        }

        // Move the piece
        next.sq[r2][f2] = next.sq[r1][f1];
        next.sq[r1][f1] = Square::empty();

        // Promotion (auto-queen)
        if piece == Piece::Pawn && (r2 == 7 || r2 == 0) {
            next.sq[r2][f2] = Square::piece(Piece::Queen, side);
        }

        // Update king pos
        if piece == Piece::King {
            if side == Side::White {
                next.white_king = (r2, f2);
            } else {
                next.black_king = (r2, f2);
            }
        }

        next.turn = side.other();
        next
    }

    /// Legal moves: pseudo-moves filtered by check.
    fn legal_moves(&self, r: usize, f: usize) -> Vec<(usize, usize)> {
        let side = match self.sq[r][f].0 {
            Some((_, s)) => s,
            None => return Vec::new(),
        };
        self.pseudo_moves(r, f)
            .into_iter()
            .filter(|&(r2, f2)| {
                let next = self.apply_move(r, f, r2, f2);
                !next.in_check(side) // 'next' flipped turn, re-check original side
            })
            .collect()
    }

    fn has_any_legal_move(&self, side: Side) -> bool {
        for r in 0..8 {
            for f in 0..8 {
                if let Some((_, s)) = self.sq[r][f].0 {
                    if s == side && !self.legal_moves(r, f).is_empty() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn in_bounds(r: i32, f: i32) -> bool {
    r >= 0 && r < 8 && f >= 0 && f < 8
}

// ── Chess app UI ──────────────────────────────────────────────────────────────

const SQ: i32 = 52;
const BOX: i32 = 8 * SQ; // 416
const OX: i32 = 18; // left margin (for rank labels)
const OY: i32 = 16; // top margin  (for file labels)
const PANEL_X: i32 = OX + BOX + 6;
const PANEL_W: i32 = 108;
const WIN_W: i32 = PANEL_X + PANEL_W + 4;
const WIN_H: i32 = OY + BOX + 28;

#[derive(PartialEq)]
enum ChessStatus {
    Playing,
    Check,
    Checkmate,
    Stalemate,
}

pub struct Chess {
    state: State,
    selected: Option<(usize, usize)>,
    legal: Vec<(usize, usize)>,
    last_from: Option<(usize, usize)>,
    last_to: Option<(usize, usize)>,
    status: ChessStatus,
    status_msg: String,
    dirty: bool,
    white_cap: Vec<Piece>,
    black_cap: Vec<Piece>,
}

impl Chess {
    pub fn new() -> Self {
        let mut c = Chess {
            state: State::start(),
            selected: None,
            legal: Vec::new(),
            last_from: None,
            last_to: None,
            status: ChessStatus::Playing,
            status_msg: String::from("White to move"),
            dirty: true,
            white_cap: Vec::new(),
            black_cap: Vec::new(),
        };
        c.update_status();
        c
    }

    fn reset(&mut self) {
        *self = Chess::new();
    }

    fn update_status(&mut self) {
        let side = self.state.turn;
        let in_check = self.state.in_check(side);
        let has_move = self.state.has_any_legal_move(side);
        self.status = if !has_move {
            if in_check {
                ChessStatus::Checkmate
            } else {
                ChessStatus::Stalemate
            }
        } else if in_check {
            ChessStatus::Check
        } else {
            ChessStatus::Playing
        };
        self.status_msg = match &self.status {
            ChessStatus::Checkmate => {
                let winner = side.other();
                let mut s = String::from(if winner == Side::White {
                    "White"
                } else {
                    "Black"
                });
                s.push_str(" wins! (Checkmate)");
                s
            }
            ChessStatus::Stalemate => String::from("Stalemate – Draw!"),
            ChessStatus::Check => {
                let mut s = String::from(if side == Side::White {
                    "White"
                } else {
                    "Black"
                });
                s.push_str(" is in Check!");
                s
            }
            ChessStatus::Playing => {
                let mut s = String::from(if side == Side::White {
                    "White"
                } else {
                    "Black"
                });
                s.push_str(" to move");
                s
            }
        };
    }

    fn sq_to_screen(&self, rank: usize, file: usize) -> (i32, i32) {
        // Rank 7 (black back) at top of board display
        let display_row = 7 - rank;
        (OX + file as i32 * SQ, OY + display_row as i32 * SQ)
    }

    fn screen_to_sq(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let lx = x - OX;
        let ly = y - OY;
        if lx < 0 || ly < 0 || lx >= BOX || ly >= BOX {
            return None;
        }
        let file = (lx / SQ) as usize;
        let display_row = (ly / SQ) as usize;
        let rank = 7 - display_row;
        Some((rank, file))
    }

    fn click_square(&mut self, rank: usize, file: usize) {
        if self.status == ChessStatus::Checkmate || self.status == ChessStatus::Stalemate {
            return;
        }
        let sq = self.state.sq[rank][file];
        if let Some(sel) = self.selected {
            if self.legal.contains(&(rank, file)) {
                // Make the move
                let prev_state = self.state.clone();
                self.state = self.state.apply_move(sel.0, sel.1, rank, file);
                // Track captured pieces
                if let Some((cap_piece, cap_side)) = prev_state.sq[rank][file].0 {
                    if cap_side == Side::White {
                        self.white_cap.push(cap_piece);
                    } else {
                        self.black_cap.push(cap_piece);
                    }
                }
                self.last_from = Some(sel);
                self.last_to = Some((rank, file));
                self.selected = None;
                self.legal = Vec::new();
                self.update_status();
                self.dirty = true;
                return;
            }
            // Clicking own piece → re-select
        }
        // Select piece
        if let Some((_p, side)) = sq.0 {
            if side == self.state.turn {
                self.selected = Some((rank, file));
                self.legal = self.state.legal_moves(rank, file);
                self.dirty = true;
                return;
            }
        }
        self.selected = None;
        self.legal = Vec::new();
        self.dirty = true;
    }

    fn draw_board(&self, canvas: &mut Canvas) {
        for rank in 0..8usize {
            for file in 0..8usize {
                let (sx, sy) = self.sq_to_screen(rank, file);
                let light = (rank + file) % 2 == 0;
                let mut col = if light {
                    Color::from_rgb(0xF0, 0xD9, 0xB5)
                } else {
                    Color::from_rgb(0xB5, 0x88, 0x63)
                };

                // Last move highlight
                if self.last_from == Some((rank, file)) || self.last_to == Some((rank, file)) {
                    col = if light {
                        Color::from_rgb(0xCC, 0xCC, 0x44)
                    } else {
                        Color::from_rgb(0xAA, 0xAA, 0x22)
                    };
                }

                // Selected highlight
                if self.selected == Some((rank, file)) {
                    col = Color::from_rgb(0x88, 0xCC, 0x44);
                }

                // King-in-check highlight
                if self.status == ChessStatus::Check || self.status == ChessStatus::Checkmate {
                    let king_pos = self.state.king_pos(self.state.turn);
                    if (rank, file) == king_pos {
                        col = Color::from_rgb(0xFF, 0x44, 0x22);
                    }
                }

                canvas.fill_rect(sx, sy, SQ, SQ, col);

                // Legal move indicator
                if self.legal.contains(&(rank, file)) {
                    if self.state.sq[rank][file].0.is_some() {
                        // Capture highlight: colored border
                        canvas.draw_rect(sx, sy, SQ, SQ, Color::from_argb(200, 0x00, 0xAA, 0x00));
                        canvas.draw_rect(
                            sx + 1,
                            sy + 1,
                            SQ - 2,
                            SQ - 2,
                            Color::from_argb(200, 0x00, 0xAA, 0x00),
                        );
                    } else {
                        // Empty square: draw a dot
                        canvas.fill_circle(
                            sx + SQ / 2,
                            sy + SQ / 2,
                            SQ / 6,
                            Color::from_argb(140, 0x00, 0x88, 0x00),
                        );
                    }
                }

                // Draw piece
                if let Some((piece, side)) = self.state.sq[rank][file].0 {
                    draw_piece(canvas, sx, sy, piece, side);
                }
            }
        }

        // Rank labels (a–h along bottom, 1–8 along left)
        for i in 0..8usize {
            let file_char = b'a' + i as u8;
            let fc = [file_char];
            let fs: &str = unsafe { core::str::from_utf8_unchecked(&fc) };
            canvas.draw_text(
                OX + i as i32 * SQ + SQ / 2 - 3,
                OY + BOX + 2,
                fs,
                Color::from_rgb(0x40, 0x40, 0x40),
            );
            let rank_digit = b'0' + (i + 1) as u8;
            let rc = [rank_digit];
            let rs: &str = unsafe { core::str::from_utf8_unchecked(&rc) };
            let display_row = 7 - i;
            canvas.draw_text(
                OX - 12,
                OY + display_row as i32 * SQ + SQ / 2 - 4,
                rs,
                Color::from_rgb(0x40, 0x40, 0x40),
            );
        }
        canvas.draw_border_sunken(OX - 1, OY - 1, BOX + 2, BOX + 2);
    }

    fn draw_panel(&self, canvas: &mut Canvas) {
        let px = PANEL_X;
        let py = OY;
        canvas.fill_rect(px, py, PANEL_W, BOX, Color::from_rgb(0xD8, 0xD4, 0xCC));
        canvas.draw_border_sunken(px, py, PANEL_W, BOX);

        canvas.draw_text(
            px + 4,
            py + 4,
            "Captured:",
            Color::from_rgb(0x20, 0x20, 0x80),
        );

        // White captured (black pieces taken)
        canvas.draw_text(px + 4, py + 18, "White:", Color::from_rgb(0x00, 0x00, 0x80));
        for (i, &p) in self.black_cap.iter().enumerate().take(16) {
            let ix = px + 4 + (i as i32 % 4) * 24;
            let iy = py + 28 + (i as i32 / 4) * 24;
            draw_piece_small(canvas, ix, iy, p, Side::Black);
        }

        // Black captured (white pieces taken)
        canvas.draw_text(
            px + 4,
            py + 100,
            "Black:",
            Color::from_rgb(0x60, 0x60, 0x60),
        );
        for (i, &p) in self.white_cap.iter().enumerate().take(16) {
            let ix = px + 4 + (i as i32 % 4) * 24;
            let iy = py + 110 + (i as i32 / 4) * 24;
            draw_piece_small(canvas, ix, iy, p, Side::White);
        }

        // Status
        let st_col = match self.status {
            ChessStatus::Checkmate => Color::from_rgb(0xCC, 0x00, 0x00),
            ChessStatus::Check => Color::from_rgb(0xCC, 0x60, 0x00),
            ChessStatus::Stalemate => Color::from_rgb(0x60, 0x60, 0x60),
            ChessStatus::Playing => Color::from_rgb(0x00, 0x00, 0x00),
        };
        let words: Vec<&str> = self.status_msg.split(' ').collect();
        let mut line = String::new();
        let mut sy = py + BOX - 80;
        for word in &words {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            if line.len() > 11 {
                canvas.draw_text(px + 4, sy, &line.as_str(), st_col);
                sy += 10;
                line = String::new();
            }
        }
        if !line.is_empty() {
            canvas.draw_text(px + 4, sy, &line.as_str(), st_col);
        }

        // New Game button
        let btn_y = py + BOX - 30;
        canvas.fill_rect(
            px + 4,
            btn_y,
            PANEL_W - 8,
            24,
            Color::from_rgb(0xD4, 0xD0, 0xC8),
        );
        canvas.draw_border_raised(px + 4, btn_y, PANEL_W - 8, 24);
        canvas.draw_text(px + 14, btn_y + 8, "New Game", Color::from_rgb(0, 0, 0));
    }
}

// ── Piece drawing ─────────────────────────────────────────────────────────────

fn piece_letter(p: Piece) -> char {
    match p {
        Piece::Pawn => 'P',
        Piece::Knight => 'N',
        Piece::Bishop => 'B',
        Piece::Rook => 'R',
        Piece::Queen => 'Q',
        Piece::King => 'K',
    }
}

fn draw_piece(canvas: &mut Canvas, sx: i32, sy: i32, piece: Piece, side: Side) {
    let (fg, bg, border) = if side == Side::White {
        (
            Color::from_rgb(0xF8, 0xF8, 0xF8),
            Color::from_rgb(0xFF, 0xFF, 0xFF),
            Color::from_rgb(0x10, 0x10, 0x10),
        )
    } else {
        (
            Color::from_rgb(0x18, 0x18, 0x18),
            Color::from_rgb(0x28, 0x28, 0x28),
            Color::from_rgb(0xA0, 0x80, 0x50),
        )
    };

    let cx = sx + SQ / 2;
    let cy = sy + SQ / 2;

    match piece {
        Piece::Pawn => {
            canvas.fill_circle(cx, cy - 8, 8, bg);
            canvas.fill_circle(cx, cy - 8, 8, bg);
            canvas.fill_rect(cx - 5, cy, 10, 12, bg);
            canvas.fill_rect(cx - 8, cy + 12, 16, 4, bg);
            circle_outline(canvas, cx, cy - 8, 8, border);
        }
        Piece::Knight => {
            canvas.fill_rect(cx - 10, cy - 12, 20, 24, bg);
            canvas.fill_rect(cx - 6, cy - 18, 14, 10, bg);
            canvas.fill_rect(cx + 2, cy - 22, 8, 12, bg);
            canvas.fill_rect(cx - 10, cy + 12, 20, 4, bg);
        }
        Piece::Bishop => {
            canvas.fill_circle(cx, cy - 10, 7, bg);
            canvas.fill_rect(cx - 4, cy - 3, 8, 20, bg);
            canvas.fill_rect(cx - 10, cy + 17, 20, 4, bg);
            canvas.set_pixel(cx, cy - 10, border);
        }
        Piece::Rook => {
            canvas.fill_rect(cx - 9, cy - 18, 18, 6, bg);
            canvas.fill_rect(cx - 6, cy - 12, 12, 28, bg);
            canvas.fill_rect(cx - 10, cy + 16, 20, 4, bg);
            // Merlons
            canvas.fill_rect(cx - 9, cy - 18, 5, 4, bg);
            canvas.fill_rect(cx + 4, cy - 18, 5, 4, bg);
        }
        Piece::Queen => {
            canvas.fill_circle(cx, cy - 8, 10, bg);
            canvas.fill_rect(cx - 9, cy + 2, 18, 18, bg);
            canvas.fill_rect(cx - 11, cy + 18, 22, 4, bg);
            // Crown points
            for &dx in &[-8i32, -4, 0, 4, 8] {
                canvas.fill_circle(cx + dx, cy - 16, 3, bg);
            }
        }
        Piece::King => {
            canvas.fill_rect(cx - 8, cy - 4, 16, 22, bg);
            canvas.fill_rect(cx - 11, cy + 18, 22, 4, bg);
            // Cross
            canvas.fill_rect(cx - 2, cy - 14, 4, 14, fg);
            canvas.fill_rect(cx - 6, cy - 10, 12, 4, fg);
        }
    }

    // Letter label for clarity at small sizes
    let l = piece_letter(piece);
    let lc = [l as u8];
    let ls: &str = unsafe { core::str::from_utf8_unchecked(&lc) };
    let lx = cx - 3;
    let ly = sy + SQ - 12;
    canvas.draw_text(lx, ly, ls, border);
    let _ = fg;
}

fn draw_piece_small(canvas: &mut Canvas, x: i32, y: i32, piece: Piece, side: Side) {
    let c = if side == Side::White {
        Color::from_rgb(0xE0, 0xE0, 0xE0)
    } else {
        Color::from_rgb(0x30, 0x30, 0x30)
    };
    let l = piece_letter(piece);
    let lc = [l as u8];
    let ls: &str = unsafe { core::str::from_utf8_unchecked(&lc) };
    canvas.fill_circle(x + 10, y + 10, 9, c);
    canvas.draw_text(
        x + 7,
        y + 7,
        ls,
        if side == Side::White {
            Color::from_rgb(0x10, 0x10, 0x80)
        } else {
            Color::from_rgb(0xE0, 0xCC, 0x88)
        },
    );
}

fn circle_outline(canvas: &mut Canvas, cx: i32, cy: i32, r: i32, c: Color) {
    let mut x = r;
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

impl App for Chess {
    fn title(&self) -> &str {
        "Chess"
    }
    fn preferred_size(&self) -> (i32, i32) {
        (WIN_W, WIN_H)
    }
    fn is_dirty(&self) -> bool {
        self.dirty
    }
    fn mark_clean(&mut self) {
        self.dirty = false;
    }

    fn on_draw(&mut self, canvas: &mut Canvas) {
        canvas.clear(Color::from_rgb(0xEC, 0xEC, 0xEC));
        self.draw_board(canvas);
        self.draw_panel(canvas);
    }

    fn on_click(&mut self, x: i32, y: i32) {
        // New Game button
        let btn_y = OY + BOX - 30;
        if crate::theme::in_rect(x, y, PANEL_X + 4, btn_y, PANEL_W - 8, 24) {
            self.reset();
            return;
        }
        if let Some((rank, file)) = self.screen_to_sq(x, y) {
            self.click_square(rank, file);
        }
    }

    fn on_key(&mut self, _sc: u8, _ch: Option<char>) {}
}
