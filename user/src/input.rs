// user/src/input.rs — input event abstraction over raw kernel events.

extern crate alloc;
use alloc::vec::Vec;

// Raw event layout expected from the kernel (C-compatible).
#[repr(C)]
pub struct RawEvent {
    pub kind: u32, // 0 = mouse_abs, 1 = key
    pub a: i32,    // mouse: abs x  | key: scancode
    pub b: i32,    // mouse: abs y  | key: character (0 = none)
    pub c: u32,    // mouse: buttons bitmask (bit0=L,bit1=R,bit2=M) | key: 1=press,0=release
}

#[derive(Clone)]
pub enum InputEvent {
    MouseMove {
        x: i32,
        y: i32,
    },
    MouseButton {
        x: i32,
        y: i32,
        button: u8,
        pressed: bool,
    },
    Key {
        scancode: u8,
        ch: Option<char>,
        pressed: bool,
    },
}

static mut LAST_BUTTONS: u32 = 0;

/// Drain all pending kernel input events into a Vec.
pub fn poll_all() -> Vec<InputEvent> {
    let mut out = Vec::new();
    let mut raw = RawEvent {
        kind: 0,
        a: 0,
        b: 0,
        c: 0,
    };

    while crate::syscall::input_poll(&mut raw) {
        match raw.kind {
            0 => {
                let mx = raw.a;
                let my = raw.b;
                // Mask out everything except the 3 physical buttons (bits 0, 1, 2)
                let buttons = raw.c & 0x07;

                // 1. Dispatch Button Events FIRST
                // This establishes Window Manager focus and drag state *before* movement.
                unsafe {
                    for bit in 0..3u8 {
                        let mask = 1u32 << bit;
                        let was = LAST_BUTTONS & mask != 0;
                        let now = buttons & mask != 0;

                        if now && !was {
                            out.push(InputEvent::MouseButton {
                                x: mx,
                                y: my,
                                button: bit,
                                pressed: true,
                            });
                        } else if !now && was {
                            out.push(InputEvent::MouseButton {
                                x: mx,
                                y: my,
                                button: bit,
                                pressed: false,
                            });
                        }
                    }
                    LAST_BUTTONS = buttons;
                }

                // 2. Dispatch MouseMove AFTER
                // Now the Window Manager knows the button is held, so it will drag correctly.
                out.push(InputEvent::MouseMove { x: mx, y: my });
            }
            1 => {
                let scancode = raw.a as u8;
                let ch_code = raw.b as u32;
                let pressed = raw.c != 0;
                let ch = char::from_u32(ch_code).filter(|c| !c.is_control());
                out.push(InputEvent::Key {
                    scancode,
                    ch,
                    pressed,
                });
            }
            _ => {}
        }
    }

    out
}
