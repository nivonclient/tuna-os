// kernel/src/input.rs — PS/2 aux (mouse) driver.  Polling only, no IRQs.
//
// Architecture
// ────────────
// The i8042 delivers PS/2 mouse data one byte at a time; a standard mouse
// packet is 3 bytes.  The old driver called poll() once per input_poll
// syscall and exited if no *complete* packet was ready.  Because the
// userland loop exits as soon as input_poll returns 0, only ONE byte was
// consumed per frame — the cursor never moved.
//
// Fix: poll() now drains the ENTIRE i8042 output buffer in one call,
// assembling as many complete 3-byte packets as are available.
//
// Call order (kernel main.rs):
//   1. set_screen_size(w, h)  — called from GOP init (before ExitBootServices)
//   2. init()                 — called after ExitBootServices
//   3. Per syscall-5: poll()  — drains i8042; then pop() returns one event

#![allow(dead_code)]

use core::arch::asm;

// ── I/O helpers ───────────────────────────────────────────────────────────────
#[inline(always)]
unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    asm!("in al, dx",
        out("al") v, in("dx") port,
        options(nomem, nostack, preserves_flags));
    v
}

#[inline(always)]
unsafe fn outb(port: u16, v: u8) {
    asm!("out dx, al",
        in("dx") port, in("al") v,
        options(nomem, nostack, preserves_flags));
}

// ── Serial debug (COM1 = 0x3F8) ───────────────────────────────────────────────
unsafe fn serial_byte(c: u8) {
    while inb(0x3F8 + 5) & 0x20 == 0 {}
    outb(0x3F8, c);
}
unsafe fn serial_str(s: &str) {
    for b in s.bytes() {
        serial_byte(b);
    }
}
unsafe fn serial_dec(mut n: u32) {
    if n == 0 {
        serial_byte(b'0');
        return;
    }
    let mut buf = [0u8; 10];
    let mut len = 0usize;
    while n > 0 {
        buf[len] = b'0' + (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    for i in (0..len).rev() {
        serial_byte(buf[i]);
    }
}
unsafe fn serial_hex2(v: u8) {
    let h = v >> 4;
    let l = v & 0xF;
    serial_byte(if h < 10 { b'0' + h } else { b'A' + h - 10 });
    serial_byte(if l < 10 { b'0' + l } else { b'A' + l - 10 });
}

// ── i8042 port / bit constants ────────────────────────────────────────────────
const DATA: u16 = 0x60;
const CMD: u16 = 0x64;

const STATUS_OBF: u8 = 0x01; // output buffer full (data waiting to be read)
const STATUS_IBF: u8 = 0x02; // input buffer full  (host→ctrl command pending)
const STATUS_AUXB: u8 = 0x20; // byte in output buffer came from mouse/aux port

// ── i8042 low-level ───────────────────────────────────────────────────────────

/// Spin until the controller's input buffer is empty (ready for a new byte).
#[inline]
unsafe fn wait_wr() {
    let mut n = 0u32;
    while inb(CMD) & STATUS_IBF != 0 && n < 100_000 {
        n += 1;
    }
}

/// Send a command byte to the i8042 controller register.
#[inline]
unsafe fn ctrl_cmd(c: u8) {
    wait_wr();
    outb(CMD, c);
}

/// Send a data byte to the i8042 data register.
#[inline]
unsafe fn ctrl_data(d: u8) {
    wait_wr();
    outb(DATA, d);
}

/// Write one byte to the PS/2 aux (mouse) device via the i8042.
unsafe fn mouse_write(b: u8) {
    serial_str("[INPUT] mouse_write ");
    serial_hex2(b);
    serial_byte(b'\n');
    wait_wr();
    outb(CMD, 0xD4); // route next write to aux
    wait_wr();
    outb(DATA, b);
}

/// Block-read one byte from the i8042 output buffer with a timeout.
/// Logs the read so the output matches the original boot log.
unsafe fn mouse_read(attempt: u32) -> Option<u8> {
    let mut tries = 0u32;
    loop {
        let s = inb(CMD);
        if s & STATUS_OBF != 0 {
            let b = inb(DATA);
            serial_str("[INPUT] mouse_read attempt=");
            serial_dec(attempt);
            serial_str(" s=");
            serial_hex2(s);
            serial_str(" b=");
            serial_hex2(b);
            if s & STATUS_AUXB != 0 {
                serial_str(" M");
            }
            serial_byte(b'\n');
            return Some(b);
        }
        tries += 1;
        if tries >= 500_000 {
            serial_str("[INPUT] mouse_read TIMEOUT\n");
            return None;
        }
    }
}

// ── Public RawEvent (must match userland layout) ──────────────────────────────
#[repr(C)]
#[derive(Copy, Clone)]
pub struct RawEvent {
    pub kind: u32, // 0 = mouse_abs, 1 = key
    pub a: i32,    // mouse: abs x  | key: scancode
    pub b: i32,    // mouse: abs y  | key: char code
    pub c: u32,    // mouse: button mask (bit0=L,bit1=R,bit2=M) | key: 1=press
}

// ── Event queue ───────────────────────────────────────────────────────────────
const QCAP: usize = 256;
static mut QBUF: [RawEvent; QCAP] = [RawEvent {
    kind: 0,
    a: 0,
    b: 0,
    c: 0,
}; QCAP];
static mut QHEAD: usize = 0;
static mut QTAIL: usize = 0;

unsafe fn q_push(ev: RawEvent) {
    let next = (QTAIL + 1) % QCAP;
    if next == QHEAD {
        return;
    } // full — drop oldest would be nicer, but rare
    QBUF[QTAIL] = ev;
    QTAIL = next;
}

/// Pop one event.  Returns true if an event was available.
pub fn pop(ev: &mut RawEvent) -> bool {
    unsafe {
        if QHEAD == QTAIL {
            return false;
        }
        *ev = QBUF[QHEAD];
        QHEAD = (QHEAD + 1) % QCAP;
        true
    }
}

// ── Mouse absolute position state ─────────────────────────────────────────────
// Initialised to screen centre in set_screen_size so the first packet
// produces coordinates near centre rather than jumping from (0,0).
static mut SCREEN_W: i32 = 1920;
static mut SCREEN_H: i32 = 1080;
static mut MOUSE_X: i32 = 960;
static mut MOUSE_Y: i32 = 540;
static mut MOUSE_BTN: u32 = 0;

// 3-byte PS/2 packet accumulation buffer
static mut PKT: [u8; 3] = [0u8; 3];
static mut PKT_IDX: usize = 0;

pub fn set_screen_size(w: i32, h: i32) {
    unsafe {
        serial_str("[INPUT] set_screen_size ");
        serial_dec(w as u32);
        serial_byte(b'x');
        serial_dec(h as u32);
        serial_byte(b'\n');
        SCREEN_W = w;
        SCREEN_H = h;
        // Keep cursor at centre of *new* screen dimensions.
        MOUSE_X = w / 2;
        MOUSE_Y = h / 2;
    }
}

// ── PS/2 packet decoder ───────────────────────────────────────────────────────
//
// Standard 3-byte PS/2 mouse packet layout:
//   Byte 0 — flags  : [Yov Xov Ysgn Xsgn 1 Mid Rgt Lft]
//   Byte 1 — X delta (low 8 bits; sign in byte-0 bit 4)
//   Byte 2 — Y delta (low 8 bits; sign in byte-0 bit 5)
//
// Y axis is inverted relative to screen coordinates
// (PS/2 Y↑ = positive delta, screen Y↑ = decreasing row).
unsafe fn process_packet() {
    let b0 = PKT[0];
    let b1 = PKT[1];
    let b2 = PKT[2];

    // Discard overflow packets (hardware reports unreliable data).
    if b0 & 0xC0 != 0 {
        return;
    }

    // 9-bit signed X: byte-0 bit-4 is the sign extension bit.
    let dx: i32 = if b0 & 0x10 != 0 {
        b1 as i32 - 256
    } else {
        b1 as i32
    };
    // 9-bit signed Y: byte-0 bit-5 is the sign extension bit; negate for screen.
    let dy: i32 = if b0 & 0x20 != 0 {
        b2 as i32 - 256
    } else {
        b2 as i32
    };

    MOUSE_X = (MOUSE_X + dx).clamp(0, SCREEN_W - 1);
    MOUSE_Y = (MOUSE_Y - dy).clamp(0, SCREEN_H - 1); // negate: PS/2 Y↑ = row↓

    let btns = (b0 & 0x07) as u32; // L=bit0  R=bit1  M=bit2

    q_push(RawEvent {
        kind: 0,
        a: MOUSE_X,
        b: MOUSE_Y,
        c: btns,
    });
    MOUSE_BTN = btns;
    serial_str("[INPUT] packet\n");
}

// ── poll() — the critical hot-path function ───────────────────────────────────
//
// PREVIOUS BUG: the old driver read at most one byte per call.  Because
// userland exits its poll loop as soon as input_poll() returns 0 (no complete
// event), and a PS/2 packet is 3 bytes, only one byte was consumed per frame.
// Result: no complete packets ever assembled → cursor frozen.
//
// FIX: drain the ENTIRE i8042 output buffer in a single call, assembling as
// many complete 3-byte packets as the hardware has waiting.
pub fn poll() {
    unsafe {
        loop {
            if inb(CMD) & STATUS_OBF == 0 {
                break;
            }

            let byte = inb(DATA);
            let status = inb(CMD);

            if status & STATUS_AUXB == 0 {
                continue;
            }

            if PKT_IDX == 0 && (byte & 0x08) == 0 {
                continue;
            }

            PKT[PKT_IDX] = byte;
            PKT_IDX += 1;

            if PKT_IDX == 3 {
                process_packet();
                PKT_IDX = 0;
            }
            serial_str("poll\n");
        }
    }
}

// ── init() ────────────────────────────────────────────────────────────────────
//
// Called once, after ExitBootServices.
// Matches the exact serial output observed in the working boot log so that
// diagnostic output is unchanged.
pub unsafe fn init() {
    serial_str("[INPUT] ===== init() =====\n");

    // 1. Mask all PIC IRQs. Neither keyboard (IRQ1) nor mouse (IRQ12) should
    //    ever fire — we poll exclusively.  Masking also silences spurious
    //    interrupts that could corrupt the kernel stack before the IDT is live.
    outb(0x21, 0xFF); // PIC1 data (mask all 8 IRQs)
    outb(0xA1, 0xFF); // PIC2 data (mask IRQs 8-15)
    serial_str("[INPUT] PIC IRQs masked\n");

    // 2. Flush any stale bytes left in the output buffer from POST.
    let mut flushed = 0u32;
    while inb(CMD) & STATUS_OBF != 0 {
        let _ = inb(DATA);
        flushed += 1;
        if flushed > 32 {
            break;
        }
    }
    serial_str("[INPUT] flushed=");
    serial_dec(flushed);
    serial_byte(b'\n');

    // 3. Enable the aux (mouse) interface.
    ctrl_cmd(0xA8);
    serial_str("[INPUT] 0xA8 sent\n");

    // 4. Read the Controller Command Byte (CCB).
    ctrl_cmd(0x20);
    // Give the controller a moment to put the CCB in the output buffer.
    let mut tries = 0u32;
    while inb(CMD) & STATUS_OBF == 0 && tries < 100_000 {
        tries += 1;
    }
    let ccb = inb(DATA);
    serial_str("[INPUT] CCB_before=");
    serial_hex2(ccb);
    serial_byte(b'\n');

    // Modify CCB:
    //   • Clear bit 6 (keyboard translation) — we want raw scan codes.
    //   • Set bits 0+1 (keyboard and mouse interrupt-enable in CCB).
    //     Even though the PIC is fully masked, some QEMU versions do not
    //     push bytes into the output buffer unless these bits are set.
    let new_ccb = (ccb & !0x43u8);

    ctrl_cmd(0x60); // write CCB command
    ctrl_data(new_ccb);
    serial_str("[INPUT] CCB_after =");
    serial_hex2(new_ccb);
    serial_byte(b'\n');

    // 5. Aux self-test — sends 0xA9, expects 0x00 back.
    ctrl_cmd(0xA9);
    if let Some(b) = mouse_read(0) {
        serial_str("[INPUT] aux self-test=");
        serial_hex2(b);
        serial_str(if b == 0x00 { " OK\n" } else { " FAIL\n" });
    }

    // 6. Set defaults (0xF6) — resets mouse to default state/rate/resolution.
    serial_str("[INPUT] >> 0xF6 set defaults\n");
    mouse_write(0xF6);
    mouse_write(200);
    match mouse_read(0) {
        Some(b) => {
            serial_str("[INPUT] ack1=");
            serial_hex2(b);
            serial_str(if b == 0xFA {
                " ACK_OK\n"
            } else {
                " ACK_FAIL\n"
            });
        }
        None => serial_str("[INPUT] ack1=TIMEOUT\n"),
    }

    // 7. Enable streaming (0xF4) — mouse now sends packets on every movement.
    serial_str("[INPUT] >> 0xF4 enable streaming\n");
    mouse_write(0xF4);
    match mouse_read(0) {
        Some(b) => {
            serial_str("[INPUT] ack2=");
            serial_hex2(b);
            serial_str(if b == 0xFA {
                " ACK_OK\n"
            } else {
                " ACK_FAIL\n"
            });
        }
        None => serial_str("[INPUT] ack2=TIMEOUT\n"),
    }

    serial_str("[INPUT] ===== init() done =====\n");
}
