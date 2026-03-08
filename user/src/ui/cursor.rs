// user/src/ui/cursor.rs — Smooth pixel-precise arrow cursor with outline and shadow.
//
// The cursor is defined as three layers drawn back-to-front:
//   1. Drop shadow  (offset +2,+2, semi-transparent black — alpha-blended)
//   2. Dark outline (1-pixel border around the filled shape)
//   3. White/grey fill (the actual visible cursor)
//
// The shape is a classic left-pointing arrow, 12 pixels wide × 20 pixels tall.
// OUTLINE defines the outer dark border; FILL defines the interior white area
// (strictly 1 pixel inside OUTLINE on all sides).

use crate::gfx::canvas::Canvas;
use crate::gfx::color::Color;

// ── Cursor pixel masks ────────────────────────────────────────────────────────
//
// Each u16 is a bitmask for columns 0..15.
// Bit 15 (MSB) = column 0 (leftmost).

const ROWS: usize = 20;

// Outer outline mask
#[rustfmt::skip]
const OUTLINE: [u16; ROWS] = [
    0b1100_0000_0000_0000,  //  0  cols 0-1
    0b1110_0000_0000_0000,  //  1  cols 0-2
    0b1111_0000_0000_0000,  //  2  cols 0-3
    0b1111_1000_0000_0000,  //  3  cols 0-4
    0b1111_1100_0000_0000,  //  4  cols 0-5
    0b1111_1110_0000_0000,  //  5  cols 0-6
    0b1111_1111_0000_0000,  //  6  cols 0-7
    0b1111_1111_1000_0000,  //  7  cols 0-8
    0b1111_1111_1100_0000,  //  8  cols 0-9
    0b1111_1111_1110_0000,  //  9  cols 0-10
    0b1111_1111_1111_0000,  // 10  cols 0-11  (widest — knee)
    0b1111_1100_0000_0000,  // 11  cols 0-5   (diagonal cut begins)
    0b1111_0110_0000_0000,  // 12  cols 0-3, 5-6
    0b1110_0111_0000_0000,  // 13  cols 0-2, 5-7
    0b1100_0011_1000_0000,  // 14  cols 0-1, 6-8
    0b1100_0001_1100_0000,  // 15  cols 0-1, 7-9
    0b1000_0000_1110_0000,  // 16  col  0,   8-10
    0b0000_0000_0110_0000,  // 17  cols 9-10
    0b0000_0000_0110_0000,  // 18  cols 9-10
    0b0000_0000_0010_0000,  // 19  col  10
];

// Fill mask — strictly 1 pixel inside OUTLINE on every exposed edge.
//
// For each row the interior columns are computed from the outline groups:
//   single group width W  → interior = inner W-2 columns
//   two disjoint groups   → interior of each group independently
//   group width ≤ 2       → no interior (outline only)
#[rustfmt::skip]
const FILL: [u16; ROWS] = [
    0b0000_0000_0000_0000,  //  0  outline width 2 → no interior
    0b0100_0000_0000_0000,  //  1  col 1
    0b0110_0000_0000_0000,  //  2  cols 1-2
    0b0111_0000_0000_0000,  //  3  cols 1-3
    0b0111_1000_0000_0000,  //  4  cols 1-4
    0b0111_1100_0000_0000,  //  5  cols 1-5
    0b0111_1110_0000_0000,  //  6  cols 1-6
    0b0111_1111_0000_0000,  //  7  cols 1-7
    0b0111_1111_1000_0000,  //  8  cols 1-8
    0b0111_1111_1100_0000,  //  9  cols 1-9
    0b0111_1111_1110_0000,  // 10  cols 1-10  (knee interior)
    0b0111_1000_0000_0000,  // 11  cols 1-4   (left group interior)
    0b0110_0000_0000_0000,  // 12  cols 1-2   (left group only; right grp width=2)
    0b0100_0010_0000_0000,  // 13  col 1 (left), col 6 (right)
    0b0000_0001_0000_0000,  // 14  col 7  (right group interior)
    0b0000_0000_1000_0000,  // 15  col 8
    0b0000_0000_0100_0000,  // 16  col 9
    0b0000_0000_0000_0000,  // 17  outline width 2 → no interior
    0b0000_0000_0000_0000,  // 18
    0b0000_0000_0000_0000,  // 19
];

// Highlight mask: brightest pixels on the top-left edge of the arrowhead.
// Draws on col 0 (the outline pixel) for rows 0-9, giving a lit-from-top-left look.
#[rustfmt::skip]
const HIGHLIGHT: [u16; ROWS] = [
    0b1000_0000_0000_0000,  //  0
    0b1000_0000_0000_0000,  //  1
    0b1000_0000_0000_0000,  //  2
    0b1000_0000_0000_0000,  //  3
    0b1000_0000_0000_0000,  //  4
    0b1000_0000_0000_0000,  //  5
    0b1000_0000_0000_0000,  //  6
    0b1000_0000_0000_0000,  //  7
    0b1000_0000_0000_0000,  //  8
    0b1000_0000_0000_0000,  //  9
    0b0000_0000_0000_0000,  // 10-19
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
    0b0000_0000_0000_0000,
];

// ── Colours ───────────────────────────────────────────────────────────────────

const SHADOW_COL: Color = Color::from_argb(90, 0x00, 0x00, 0x00);
const OUTLINE_COL: Color = Color::from_rgb(0x10, 0x10, 0x10);
const FILL_TOP_COL: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);
const FILL_BOT_COL: Color = Color::from_rgb(0xCC, 0xCC, 0xCC);
const HILIGHT_COL: Color = Color::from_rgb(0xFF, 0xFF, 0xFF);

// ── Public draw function ──────────────────────────────────────────────────────

/// Draw the cursor with hotspot at (x, y).
/// Must be called last in the frame so it appears above all other content.
pub fn draw(canvas: &mut Canvas, x: i32, y: i32) {
    // Layer 1 — drop shadow (2px down-right, alpha-blended semi-transparent)
    draw_mask_blended(canvas, x + 2, y + 2, &OUTLINE, SHADOW_COL);

    // Layer 2 — dark outline
    draw_mask(canvas, x, y, &OUTLINE, OUTLINE_COL);

    // Layer 3 — gradient fill (top-white to bottom-light-grey)
    draw_mask_gradient(canvas, x, y, &FILL, FILL_TOP_COL, FILL_BOT_COL);

    // Layer 4 — highlight on left edge
    draw_mask(canvas, x, y, &HIGHLIGHT, HILIGHT_COL);
}

// ── Internal helpers ──────────────────────────────────────────────────────────

/// Draw a single opaque colour over every set bit in `mask`.
#[inline]
fn draw_mask(canvas: &mut Canvas, ox: i32, oy: i32, mask: &[u16; ROWS], col: Color) {
    for (row, &bits) in mask.iter().enumerate() {
        let py = oy + row as i32;
        let mut b = bits;
        let mut col_idx: i32 = 0;
        while b != 0 {
            if b & 0x8000 != 0 {
                canvas.set_pixel(ox + col_idx, py, col);
            }
            b <<= 1;
            col_idx += 1;
        }
    }
}

/// Draw with alpha blending over every set bit — used for the semi-transparent shadow.
#[inline]
fn draw_mask_blended(canvas: &mut Canvas, ox: i32, oy: i32, mask: &[u16; ROWS], col: Color) {
    for (row, &bits) in mask.iter().enumerate() {
        let py = oy + row as i32;
        let mut b = bits;
        let mut col_idx: i32 = 0;
        while b != 0 {
            if b & 0x8000 != 0 {
                let px = ox + col_idx;
                let dst = canvas.get_pixel(px, py);
                canvas.set_pixel(px, py, dst.blend(col));
            }
            b <<= 1;
            col_idx += 1;
        }
    }
}

/// Draw a vertically-interpolated gradient over every set bit.
#[inline]
fn draw_mask_gradient(
    canvas: &mut Canvas,
    ox: i32,
    oy: i32,
    mask: &[u16; ROWS],
    top: Color,
    bot: Color,
) {
    for (row, &bits) in mask.iter().enumerate() {
        let t = (row as u32 * 256) / ROWS as u32;
        let col = top.lerp(bot, t);
        let py = oy + row as i32;
        let mut b = bits;
        let mut col_idx: i32 = 0;
        while b != 0 {
            if b & 0x8000 != 0 {
                canvas.set_pixel(ox + col_idx, py, col);
            }
            b <<= 1;
            col_idx += 1;
        }
    }
}
