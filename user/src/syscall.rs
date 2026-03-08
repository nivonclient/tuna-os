// user/src/syscall.rs — raw syscall interface to the hobby kernel.
//
// Syscall numbers (kernel-defined):
//   0  shutdown()
//   1  restart()
//   2  fb_get_info(w: *mut u32, h: *mut u32)
//   3  fb_blit(buf: *const u32, width: u32, height: u32)
//   4  fb_present()
//   5  input_poll(ev: *mut RawEvent) -> i64   (1 = event, 0 = none)
//   6  get_ticks() -> u64   (milliseconds since boot, returned in rax)
//   7  sleep_ms(ms: u64)

use crate::input::RawEvent;

#[inline(always)]
unsafe fn syscall0(num: u64) -> u64 {
    let ret: u64;
    core::arch::asm!(
        "syscall",
        inlateout("rax") num => ret,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

#[inline(always)]
unsafe fn syscall1(num: u64, a1: u64) -> u64 {
    let ret: u64;
    core::arch::asm!(
        "syscall",
        inlateout("rax") num => ret,
        in("rdi") a1,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

#[inline(always)]
unsafe fn syscall2(num: u64, a1: u64, a2: u64) -> u64 {
    let ret: u64;
    core::arch::asm!(
        "syscall",
        inlateout("rax") num => ret,
        in("rdi") a1,
        in("rsi") a2,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

#[inline(always)]
unsafe fn syscall3(num: u64, a1: u64, a2: u64, a3: u64) -> u64 {
    let ret: u64;
    core::arch::asm!(
        "syscall",
        inlateout("rax") num => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack),
    );
    ret
}

// ── Public API ────────────────────────────────────────────────────────────────

pub fn shutdown() -> ! {
    unsafe {
        syscall0(0);
    }
    loop {}
}

pub fn restart() -> ! {
    unsafe {
        syscall0(1);
    }
    loop {}
}

pub fn fb_get_info() -> (u32, u32) {
    // Read directly from boot params at 0x3FF000 — no syscall needed.
    // This is the most reliable path since it doesn't depend on the
    // syscall mechanism being fully functional at startup.
    use crate::boot_params::{BootParams, BOOT_PARAMS_ADDR, BOOT_PARAMS_MAGIC};
    unsafe {
        let bp = BOOT_PARAMS_ADDR as *const BootParams;
        if (*bp).magic == BOOT_PARAMS_MAGIC && (*bp).fb_width > 0 {
            return ((*bp).fb_width, (*bp).fb_height);
        }
    }
    // Fallback: syscall
    let mut w = 0u32;
    let mut h = 0u32;
    unsafe {
        syscall2(2, &mut w as *mut u32 as u64, &mut h as *mut u32 as u64);
    }
    (w, h)
}

pub fn fb_blit(buf: *const u32, width: u32, height: u32) {
    // Write directly to the linear framebuffer — bypasses the syscall
    // dispatcher entirely, which is the most reliable approach at ring 0.
    use crate::boot_params::{BootParams, BOOT_PARAMS_ADDR, BOOT_PARAMS_MAGIC};
    unsafe {
        let bp = BOOT_PARAMS_ADDR as *const BootParams;
        if (*bp).magic != BOOT_PARAMS_MAGIC || (*bp).fb_base == 0 {
            // Fallback to syscall
            syscall3(3, buf as u64, width as u64, height as u64);
            return;
        }
        let dst_base = (*bp).fb_base as *mut u32;
        let stride = (*bp).fb_stride as usize;
        let fb_w = ((*bp).fb_width as usize).min(width as usize);
        let fb_h = ((*bp).fb_height as usize).min(height as usize);
        let is_bgr = (*bp).fb_is_bgr != 0;

        for row in 0..fb_h {
            let src_row = buf.add(row * width as usize);
            let dst_row = dst_base.add(row * stride);
            if !is_bgr {
                for col in 0..fb_w {
                    let px = *src_row.add(col);
                    // ARGB → ABGR (swap R and B for BGR framebuffer)
                    let swapped = (px & 0xFF00_FF00)
                        | ((px & 0x00FF_0000) >> 16)
                        | ((px & 0x0000_00FF) << 16);
                    *dst_row.add(col) = swapped;
                }
            } else {
                core::ptr::copy_nonoverlapping(src_row, dst_row, fb_w);
            }
        }
    }
}

pub fn fb_present() {
    unsafe {
        syscall0(4);
    }
}

pub fn input_poll(ev: &mut RawEvent) -> bool {
    unsafe { syscall1(5, ev as *mut RawEvent as u64) != 0 }
}

pub fn get_ticks() -> u64 {
    unsafe { syscall0(6) }
}

pub fn sleep_ms(ms: u64) {
    unsafe {
        syscall1(7, ms);
    }
}
