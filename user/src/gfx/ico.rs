// user/src/gfx/ico.rs — ICO file parser.
//
// Supports images stored as 32bpp BGRA DIBs inside ICO containers.
// Returns a Vec<u32> of ARGB pixels, width, and height for the best-fit image.

extern crate alloc;
use alloc::vec::Vec;

fn read_u16_le(data: &[u8], off: usize) -> u16 {
    if off + 1 >= data.len() {
        return 0;
    }
    u16::from_le_bytes([data[off], data[off + 1]])
}

fn read_u32_le(data: &[u8], off: usize) -> u32 {
    if off + 3 >= data.len() {
        return 0;
    }
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

fn read_i32_le(data: &[u8], off: usize) -> i32 {
    read_u32_le(data, off) as i32
}

/// Parse an ICO file, returning ARGB pixels + dimensions of the best image.
/// "Best" = largest image not exceeding `max_size`, preferring 32-bit colour.
pub fn parse_ico(data: &[u8], max_size: u32) -> Option<(Vec<u32>, u32, u32)> {
    if data.len() < 6 {
        return None;
    }
    if read_u16_le(data, 0) != 0 {
        return None;
    } // reserved
    if read_u16_le(data, 2) != 1 {
        return None;
    } // type must be 1 (icon)
    let count = read_u16_le(data, 4) as usize;
    if count == 0 {
        return None;
    }

    let mut best_w = 0u32;
    let mut best_off = 0usize;

    for i in 0..count {
        let entry = 6 + i * 16;
        if entry + 16 > data.len() {
            break;
        }
        let w = data[entry] as u32;
        let w = if w == 0 { 256 } else { w }; // 0 means 256
        let bpp = read_u16_le(data, entry + 6);
        let img_off = read_u32_le(data, entry + 12) as usize;

        if w <= max_size && bpp == 32 && w > best_w {
            best_w = w;
            best_off = img_off;
        }
    }
    // Fallback: accept any bpp
    if best_w == 0 {
        for i in 0..count {
            let entry = 6 + i * 16;
            if entry + 16 > data.len() {
                break;
            }
            let w = data[entry] as u32;
            let w = if w == 0 { 256 } else { w };
            let img_off = read_u32_le(data, entry + 12) as usize;
            if w <= max_size && w > best_w {
                best_w = w;
                best_off = img_off;
            }
        }
    }
    if best_w == 0 {
        return None;
    }
    decode_dib(data, best_off)
}

fn decode_dib(data: &[u8], off: usize) -> Option<(Vec<u32>, u32, u32)> {
    if off + 40 > data.len() {
        return None;
    }
    let hdr_size = read_u32_le(data, off) as usize;
    if hdr_size < 40 {
        return None;
    }
    let width = read_i32_le(data, off + 4).unsigned_abs();
    let height_raw = read_i32_le(data, off + 8);
    let bpp = read_u16_le(data, off + 14);
    // ICO height in DIB is 2× actual height (includes XOR + AND masks)
    let height = (height_raw.unsigned_abs()) / 2;

    let pixel_off = off + hdr_size;
    let mut pixels: Vec<u32> = Vec::with_capacity((width * height) as usize);

    match bpp {
        32 => {
            for row in 0..height {
                // DIBs are bottom-up
                let src_row = height - 1 - row;
                for col in 0..width {
                    let p = pixel_off + (src_row * width + col) as usize * 4;
                    if p + 3 >= data.len() {
                        pixels.push(0);
                        continue;
                    }
                    let b = data[p] as u32;
                    let g = data[p + 1] as u32;
                    let r = data[p + 2] as u32;
                    let a = data[p + 3] as u32;
                    pixels.push((a << 24) | (r << 16) | (g << 8) | b);
                }
            }
        }
        24 => {
            let row_bytes = ((width * 3 + 3) & !3) as usize;
            for row in 0..height {
                let src_row = height - 1 - row;
                for col in 0..width {
                    let p = pixel_off + src_row as usize * row_bytes + col as usize * 3;
                    if p + 2 >= data.len() {
                        pixels.push(0xFF_00_00_00);
                        continue;
                    }
                    let b = data[p] as u32;
                    let g = data[p + 1] as u32;
                    let r = data[p + 2] as u32;
                    pixels.push(0xFF_00_00_00 | (r << 16) | (g << 8) | b);
                }
            }
        }
        _ => return None,
    }

    Some((pixels, width, height))
}
