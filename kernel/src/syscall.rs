// kernel/src/syscall.rs — SYSCALL/SYSRET handler + kernel state.
//
// Syscall ABI (matches userland src/syscall.rs):
//   rax = number, rdi rsi rdx = args
//   return value in rax
//
//   0  shutdown()
//   1  restart()
//   2  fb_get_info(w: *mut u32, h: *mut u32)
//   3  fb_blit(buf: *const u32, w: u32, h: u32)
//   4  fb_present()
//   5  input_poll(ev: *mut RawEvent) → 1 if event, 0 if empty
//   6  get_ticks() → u64 ms
//   7  sleep_ms(ms: u64)

use core::arch::{asm, naked_asm};
use core::sync::atomic::{AtomicU64, Ordering};

use crate::input::{pop, RawEvent};

// ── Kernel framebuffer state (set before jumping to userland) ─────────────────
pub static mut FB_BASE: u64 = 0;
pub static mut FB_WIDTH: u32 = 0;
pub static mut FB_HEIGHT: u32 = 0;
pub static mut FB_STRIDE: u32 = 0; // pixels_per_scanline
pub static mut FB_IS_BGR: bool = true;

static TICKS_MS: AtomicU64 = AtomicU64::new(0);

pub fn tick_ms(delta: u64) {
    TICKS_MS.fetch_add(delta, Ordering::Relaxed);
}

// ── MSR addresses ─────────────────────────────────────────────────────────────
const MSR_EFER: u32 = 0xC000_0080;
const MSR_STAR: u32 = 0xC000_0081;
const MSR_LSTAR: u32 = 0xC000_0082;
const MSR_SFMASK: u32 = 0xC000_0084;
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

#[inline]
unsafe fn wrmsr(reg: u32, val: u64) {
    asm!(
        "wrmsr",
        in("ecx") reg,
        in("eax") (val & 0xFFFF_FFFF) as u32,
        in("edx") (val >> 32) as u32,
        options(nomem, nostack),
    );
}

#[inline]
unsafe fn rdmsr(reg: u32) -> u64 {
    let lo: u32;
    let hi: u32;
    asm!("rdmsr", in("ecx") reg, out("eax") lo, out("edx") hi, options(nomem, nostack));
    (hi as u64) << 32 | lo as u64
}

/// Enable SYSCALL instruction and point LSTAR at our handler.
/// `code64_sel`  = kernel CS (e.g. 0x08)
/// `user_cs_sel` = user   CS (e.g. 0x1B)
pub unsafe fn init(code64_sel: u16, user_cs_sel: u16) {
    // Set EFER.SCE (bit 0)
    wrmsr(MSR_EFER, rdmsr(MSR_EFER) | 1);

    // STAR[47:32] = kernel CS   → SYSCALL loads CS from here
    // STAR[63:48] = user CS - 16 → SYSRET  adds 16 to get user CS
    let star: u64 = ((code64_sel as u64) << 32) | (((user_cs_sel - 16) as u64) << 48);
    wrmsr(MSR_STAR, star);
    wrmsr(MSR_LSTAR, syscall_entry as u64);

    // SFMASK: clear IF on syscall entry (disable interrupts in handler)
    wrmsr(MSR_SFMASK, 0x0200);
}

// ── Kernel stack ──────────────────────────────────────────────────────────────
// 16-byte aligned so the sysv64 ABI stack-alignment requirement is met
// (we push 8 × 8 = 64 bytes, then `sub rsp, 8` → 16-byte aligned before call).
#[repr(C, align(16))]
pub struct KernelStack([u8; 8192]);

pub static mut KSTACK: KernelStack = KernelStack([0u8; 8192]);
static mut USER_RSP_SAVE: u64 = 0;

// ── Syscall entry (naked) ─────────────────────────────────────────────────────
// On SYSCALL: RCX = return RIP, R11 = saved RFLAGS, RSP = user stack.
// We switch to KSTACK, preserve callee-saved registers, dispatch, then SYSRET.
#[unsafe(naked)]
unsafe extern "C" fn syscall_entry() {
    naked_asm!(
        // Save user RSP and switch to the top of the kernel stack.
        // KSTACK is 8192 bytes; sym gives the base address, so +8192 = top.
        "mov [{user_rsp}], rsp",
        "lea rsp, [{kstack} + 8192]",

        // Preserve return address (RCX) and saved RFLAGS (R11).
        "push rcx",
        "push r11",

        // Preserve callee-saved registers we might clobber in Rust.
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",

        // Build call: syscall_dispatch(a=rdi, b=rsi, c=rdx, nr=rcx)
        // rdi/rsi/rdx already hold userland args 1-3; move syscall nr from rax.
        "mov rcx, rax",
        "sub rsp, 8",        // maintain 16-byte alignment before call
        "call {dispatch}",
        "add rsp, 8",

        // Restore callee-saved registers.
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",

        // Restore saved RFLAGS and return RIP.
        "pop r11",
        "pop rcx",

        // Restore caller stack.
        "mov rsp, [{user_rsp}]",

        // Ring-0 return: restore flags then jump to saved RIP.
        // We stay at CPL=0 — sysretq would switch to CPL=3 which faults
        // because the identity-mapped pages have no user-mode bit.
        "push r11",
        "popfq",
        "jmp rcx",

        user_rsp = sym USER_RSP_SAVE,
        kstack   = sym KSTACK,
        dispatch = sym syscall_dispatch,
    );
}

// ── Dispatcher ────────────────────────────────────────────────────────────────
// sysv64 calling convention: rdi=a, rsi=b, rdx=c, rcx=nr
#[no_mangle]
unsafe extern "sysv64" fn syscall_dispatch(a: u64, b: u64, c: u64, nr: u64) -> u64 {
    match nr {
        // 0 — shutdown
        0 => {
            shutdown_impl();
        }
        // 1 — restart
        1 => {
            restart_impl();
        }
        // 2 — fb_get_info(w: *mut u32, h: *mut u32)
        2 => {
            let w_ptr = a as *mut u32;
            let h_ptr = b as *mut u32;
            if !w_ptr.is_null() {
                *w_ptr = FB_WIDTH;
            }
            if !h_ptr.is_null() {
                *h_ptr = FB_HEIGHT;
            }
            return 0;
        }
        // 3 — fb_blit(src: *const u32, w: u32, h: u32)
        3 => {
            fb_blit_impl(a as *const u32, b as u32, c as u32);
            return 0;
        }
        // 4 — fb_present() — no-op (direct linear fb)
        4 => return 0,
        // 5 — input_poll(ev: *mut RawEvent) → 1 | 0
        5 => {
            let ev_ptr = a as *mut RawEvent;
            if ev_ptr.is_null() {
                return 0;
            }
            serial_str("sys5\n");
            crate::input::poll();
            return if pop(&mut *ev_ptr) { 1 } else { 0 };
        }
        // 6 — get_ticks() → u64 ms
        6 => return TICKS_MS.load(Ordering::Relaxed),
        // 7 — sleep_ms(ms)
        7 => {
            sleep_impl(a);
            return 0;
        }
        _ => return u64::MAX,
    }
}

// ── UEFI runtime services (saved before ExitBootServices) ────────────────────
pub static mut RT_RESET_SYSTEM: Option<unsafe extern "efiapi" fn(u32, usize, usize, *const u8)> =
    None;

unsafe fn shutdown_impl() -> ! {
    if let Some(f) = RT_RESET_SYSTEM {
        f(2 /*EfiResetShutdown*/, 0, 0, core::ptr::null());
    }
    loop {
        asm!("hlt", options(nomem, nostack));
    }
}

unsafe fn restart_impl() -> ! {
    if let Some(f) = RT_RESET_SYSTEM {
        f(0 /*EfiResetCold*/, 0, 0, core::ptr::null());
    }
    loop {
        asm!("hlt", options(nomem, nostack));
    }
}

// ── Framebuffer blit ──────────────────────────────────────────────────────────
// Copies an ARGB8888 buffer from userland to the hardware linear framebuffer.
// If the hardware uses BGR byte order, R and B channels are swapped on the fly.
unsafe fn fb_blit_impl(src: *const u32, src_w: u32, src_h: u32) {
    let dst_base = FB_BASE as *mut u32;
    let stride = FB_STRIDE as usize;
    let fb_w = (FB_WIDTH.min(src_w)) as usize;
    let fb_h = (FB_HEIGHT.min(src_h)) as usize;
    let is_bgr = FB_IS_BGR;

    for row in 0..fb_h {
        let src_row = src.add(row * src_w as usize);
        let dst_row = dst_base.add(row * stride);
        if is_bgr {
            for col in 0..fb_w {
                let px = *src_row.add(col);
                // Swap R[23:16] ↔ B[7:0], keep A[31:24] and G[15:8] in place.
                let swapped =
                    (px & 0xFF00_FF00) | ((px & 0x00FF_0000) >> 16) | ((px & 0x0000_00FF) << 16);
                *dst_row.add(col) = swapped;
            }
        } else {
            // Straight copy — use copy_nonoverlapping for auto-vectorisation.
            core::ptr::copy_nonoverlapping(src_row, dst_row, fb_w);
        }
    }
}

// ── Tick / sleep ─────────────────────────────────────────────────────────────
// Without a PIT/HPET driver we busy-spin.  ~500 000 pauses ≈ 1 ms on 1 GHz+.
unsafe fn sleep_impl(ms: u64) {
    let iters = ms * 500_000;
    for _ in 0..iters {
        asm!("pause", options(nomem, nostack));
    }
    TICKS_MS.fetch_add(ms, Ordering::Relaxed);
}

/// Increment the tick counter from an external caller (e.g. a timer stub).
pub fn advance_ticks(ms: u64) {
    TICKS_MS.fetch_add(ms, Ordering::Relaxed);
}
