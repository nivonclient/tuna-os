// kernel/src/idt.rs — Minimal IDT for exception handling.
// Sets up 256-entry IDT; exceptions halt.

use core::arch::{asm, naked_asm};

// ── IDT gate descriptor (64-bit interrupt gate) ────────────────────────────────
#[repr(C, packed)]
#[derive(Copy, Clone)]
pub struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    _zero: u32,
}

impl IdtEntry {
    pub const fn null() -> Self {
        Self {
            offset_low: 0,
            selector: 0,
            ist: 0,
            type_attr: 0,
            offset_mid: 0,
            offset_high: 0,
            _zero: 0,
        }
    }

    // type_attr: 0x8E = present, ring 0, 64-bit interrupt gate
    pub fn new(handler: u64, selector: u16) -> Self {
        Self {
            offset_low: (handler & 0xFFFF) as u16,
            selector,
            ist: 0,
            type_attr: 0x8E,
            offset_mid: ((handler >> 16) & 0xFFFF) as u16,
            offset_high: (handler >> 32) as u32,
            _zero: 0,
        }
    }
}

#[repr(C, packed)]
pub struct Idtr {
    pub limit: u16,
    pub base: u64,
}

pub static mut IDT: [IdtEntry; 256] = [IdtEntry::null(); 256];

// Generic exception stub — pushes vector number and jumps to common handler.
// Uses #[unsafe(naked)] + naked_asm! (stable since Rust 1.88).
macro_rules! make_stub {
    ($name:ident, $vec:expr) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $name() {
            naked_asm!(
                "push {vec}",
                "jmp {handler}",
                vec     = const $vec as u64,
                handler = sym exception_common,
            );
        }
    };
}

make_stub!(stub_de, 0);
make_stub!(stub_db, 1);
make_stub!(stub_nmi, 2);
make_stub!(stub_bp, 3);
make_stub!(stub_of, 4);
make_stub!(stub_br, 5);
make_stub!(stub_ud, 6);
make_stub!(stub_nm, 7);
make_stub!(stub_df, 8);
make_stub!(stub_ts, 10);
make_stub!(stub_np, 11);
make_stub!(stub_ss, 12);
make_stub!(stub_gp, 13);
make_stub!(stub_pf, 14);
make_stub!(stub_mf, 16);
make_stub!(stub_ac, 17);
make_stub!(stub_mc, 18);
make_stub!(stub_xm, 19);

// Common handler — spin halt.
// In a real kernel: read the error code + RIP from the stack and log them.
unsafe extern "C" fn exception_common() -> ! {
    loop {
        asm!("hlt", options(nomem, nostack));
    }
}

/// Install IDT.
/// `code_selector` = 64-bit kernel code segment selector (usually 0x08).
pub unsafe fn init(code_selector: u16) {
    macro_rules! set {
        ($vec:expr, $stub:ident) => {
            IDT[$vec] = IdtEntry::new($stub as u64, code_selector);
        };
    }

    set!(0, stub_de);
    set!(1, stub_db);
    set!(2, stub_nmi);
    set!(3, stub_bp);
    set!(4, stub_of);
    set!(5, stub_br);
    set!(6, stub_ud);
    set!(7, stub_nm);
    set!(8, stub_df);
    set!(10, stub_ts);
    set!(11, stub_np);
    set!(12, stub_ss);
    set!(13, stub_gp);
    set!(14, stub_pf);
    set!(16, stub_mf);
    set!(17, stub_ac);
    set!(18, stub_mc);
    set!(19, stub_xm);

    let idtr = Idtr {
        limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
        base: IDT.as_ptr() as u64,
    };
    asm!("lidt [{0}]", in(reg) &idtr, options(readonly, nostack, preserves_flags));
}
