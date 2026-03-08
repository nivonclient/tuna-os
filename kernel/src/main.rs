// kernel/src/main.rs

#![no_std]
#![no_main]
#![allow(static_mut_refs)]

mod boot_params;
mod elf;
mod gop;
mod idt;
mod input;
mod loader;
mod syscall;
mod uefi;

use core::arch::asm;
use core::panic::PanicInfo;
use core::slice;

use uefi::{
    con_print, BootServices, EfiHandle, EfiStatus, MemoryDescriptor, SystemTable, EFI_SUCCESS,
};

unsafe fn debug_putc(c: u8) {
    let port = 0x3F8; // COM1
                      // Wait for transmitter holding register empty
    while (inb(port + 5) & 0x20) == 0 {}
    outb(port, c);
}

unsafe fn debug_print(s: &str) {
    for &b in s.as_bytes() {
        debug_putc(b);
    }
}

// Reuse inb/outb from input.rs or define locally
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", out("al") val, in("dx") port, options(nomem, nostack));
    val
}

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
}

#[no_mangle]
pub extern "efiapi" fn efi_main(
    image_handle: EfiHandle,
    system_table: *mut SystemTable,
) -> EfiStatus {
    unsafe { main_impl(image_handle, system_table) }
}

unsafe fn main_impl(image_handle: EfiHandle, st: *mut SystemTable) -> EfiStatus {
    let bs = (*st).boot_services;
    let con = (*st).con_out;

    print(con, "TunaOS Kernel v0.1 starting...\r\n");

    // ── 1. GOP ───────────────────────────────────────────────────────────────
    print(con, "Initialising graphics...\r\n");
    let fb = match gop::init(bs, image_handle) {
        Some(f) => f,
        None => {
            print(con, "ERROR: No GOP framebuffer\r\n");
            loop {}
        }
    };
    syscall::FB_BASE = fb.base;
    syscall::FB_WIDTH = fb.width;
    syscall::FB_HEIGHT = fb.height;
    syscall::FB_STRIDE = fb.pixels_per_scanline;
    syscall::FB_IS_BGR = fb.format == gop::PixelFormat::Bgr;
    input::set_screen_size(fb.width as i32, fb.height as i32);
    print_u32(con, "  Width:  ", fb.width);
    print_u32(con, "  Height: ", fb.height);

    // ── 1b. Write boot params to fixed address 0x3FF000 ─────────────────────────
    {
        use boot_params::{BootParams, BOOT_PARAMS_ADDR, BOOT_PARAMS_MAGIC};
        // Allocate the page (AllocateAddress = type 2)
        let mut bp_addr: uefi::EfiPhysAddr = BOOT_PARAMS_ADDR;
        ((*bs).allocate_pages)(2, 2, 1, &mut bp_addr);
        // Write params (even if alloc failed at this addr, try anyway — UEFI
        // identity-maps low memory so the page may already be accessible)
        let bp = bp_addr as *mut BootParams;
        core::ptr::write_bytes(bp as *mut u8, 0, 4096);
        (*bp).magic = BOOT_PARAMS_MAGIC;
        (*bp).fb_base = fb.base;
        (*bp).fb_width = fb.width;
        (*bp).fb_height = fb.height;
        (*bp).fb_stride = fb.pixels_per_scanline;
        (*bp).fb_is_bgr = if fb.format == gop::PixelFormat::Bgr {
            1
        } else {
            0
        };
    }

    // ── 1b. Write boot params to 0x3FF000 ────────────────────────────────────
    {
        use boot_params::{BootParams, BOOT_PARAMS_ADDR, BOOT_PARAMS_MAGIC};
        let mut bp_addr: uefi::EfiPhysAddr = BOOT_PARAMS_ADDR;
        let st_bp = ((*bs).allocate_pages)(2, 2, 1, &mut bp_addr);
        if st_bp != EFI_SUCCESS {
            bp_addr = BOOT_PARAMS_ADDR;
        } // try anyway
        let bp = bp_addr as *mut BootParams;
        core::ptr::write_bytes(bp as *mut u8, 0, 4096);
        (*bp).magic = BOOT_PARAMS_MAGIC;
        (*bp).fb_base = fb.base;
        (*bp).fb_width = fb.width;
        (*bp).fb_height = fb.height;
        (*bp).fb_stride = fb.pixels_per_scanline;
        (*bp).fb_is_bgr = if fb.format == gop::PixelFormat::Bgr {
            1
        } else {
            0
        };
        print(con, "  Boot params written\r\n");
    }

    // ── 2. Load desktop.elf ──────────────────────────────────────────────────
    print(con, "Loading desktop.elf...\r\n");
    let (elf_buf, elf_size) = match loader::read_desktop_elf(bs, image_handle, con) {
        Some(v) => v,
        None => {
            print(con, "ERROR: desktop.elf not found\r\n");
            loop {}
        }
    };
    print(con, "  ELF read OK\r\n");

    // ── 3. Parse and load ELF ────────────────────────────────────────────────
    let elf_data = slice::from_raw_parts(elf_buf, elf_size);
    let loaded = match elf::load_elf(elf_data, bs, con) {
        Some(l) => l,
        None => {
            print(con, "ERROR: ELF load failed\r\n");
            loop {}
        }
    };
    print(con, "  ELF loaded OK\r\n");

    // ── 4. Save runtime services ──────────────────────────────────────────────
    let rt = (*st).runtime_services;
    let reset_fn: unsafe extern "efiapi" fn(u32, usize, usize, *const u8) =
        core::mem::transmute((*rt).reset_system as usize);
    syscall::RT_RESET_SYSTEM = Some(reset_fn);

    // ── 5. Exit boot services ────────────────────────────────────────────────
    // Disable the UEFI watchdog timer (default fires after 5 minutes but
    // some firmware fires it earlier on unexpected exits).
    {
        type WdtFn = unsafe extern "efiapi" fn(usize, u64, usize, *const u16) -> EfiStatus;
        let f: WdtFn = core::mem::transmute((*bs).set_watchdog_timer);
        f(0, 0, 0, core::ptr::null());
    }
    print(con, "Exiting boot services...\r\n");
    let map_key = get_memory_map_key(bs);
    let st_exit = ((*bs).exit_boot_services)(image_handle, map_key);
    if st_exit != EFI_SUCCESS {
        let k2 = get_memory_map_key(bs);
        ((*bs).exit_boot_services)(image_handle, k2);
    }
    // ── No UEFI calls past this point ────────────────────────────────────────

    // ── 6a. Switch to our own stack IMMEDIATELY ───────────────────────────────
    // The UEFI stack lives in EfiBootServicesData which the firmware just freed.
    // Any function call or local variable push on that stack may corrupt memory
    // or fault.  Switch to KSTACK (EfiLoaderData — persists forever) first.
    asm!(
        "lea rsp, [{kstack} + 8192]",
        "xor rbp, rbp",
        kstack = sym syscall::KSTACK,
        options(nostack),
    );

    // ── 6b. GDT, IDT, SYSCALL, input, framebuffer clear ──────────────────────
    //
    // These run under UEFI's page tables (still active at this point).
    // For Path A (direct load), the GDT/IDT statics at ~0x400xxx stay valid
    // forever because the ELF IS at 0x400000 and identity-mapped normally.
    //
    // For Path B (trampoline), the trampoline itself reloads GDTR and IDTR
    // from its own page (outside the ELF virtual range, identity-mapped in new
    // tables) before switching CR3.  So setup_gdt/idt here just sets up the
    // segments for the brief window between now and the trampoline jump.
    setup_gdt();
    idt::init(0x08);

    // Enable SSE (required for floating-point operations in userland)
    unsafe {
        let mut cr4: u64;
        asm!("mov {}, cr4", out(reg) cr4, options(nostack));
        cr4 |= 1 << 9; // OSFXSR – enable SSE instructions and FXSAVE/FXRSTOR
        cr4 |= 1 << 10; // OSXMMEXCPT – enable SIMD floating-point exceptions
        asm!("mov cr4, {}", in(reg) cr4, options(nostack));

        // Initialize x87 FPU (optional but safe)
        asm!("fninit", options(nostack));
    }

    syscall::init(0x08, 0x1B);
    input::init();
    clear_fb();

    unsafe {
        if loaded.trampoline != 0 {
            let tramp = loaded.trampoline;
            debug_print("\n");
            debug_print("Trampoline first 16 bytes: ");
            let ptr = tramp as *const u8;
            for i in 0..16 {
                let b = *ptr.add(i);
                let hi = (b >> 4) & 0xF;
                let lo = b & 0xF;
                debug_putc(if hi < 10 { b'0' + hi } else { b'A' + (hi - 10) });
                debug_putc(if lo < 10 { b'0' + lo } else { b'A' + (lo - 10) });
                debug_putc(b' ');
            }
            debug_print("\n");
            debug_print("Kernel: about to jump to ");
            debug_print("trampoline at 0x");
            // crude hex output (you can improve later)
            let addr = tramp;
            for i in (0..16).rev() {
                let nibble = (addr >> (i * 4)) & 0xF;
                let c = if nibble < 10 {
                    b'0' + nibble as u8
                } else {
                    b'A' + (nibble as u8 - 10)
                };
                debug_putc(c);
            }
            debug_print("\n");
        } else {
            debug_print("entry at 0x");
            let addr = loaded.entry;
            for i in (0..16).rev() {
                let nibble = (addr >> (i * 4)) & 0xF;
                let c = if nibble < 10 {
                    b'0' + nibble as u8
                } else {
                    b'A' + (nibble as u8 - 10)
                };
                debug_putc(c);
            }
            debug_print("\n");
        }
    }

    // ── 7. Enter userland ─────────────────────────────────────────────────────
    if loaded.trampoline != 0 {
        let tramp = loaded.trampoline;
        // Path B: jump to the self-contained trampoline.
        // NO UEFI calls past this point — boot services are gone.
        // The trampoline handles GDT/IDT/CR3/RSP itself.
        asm!(
            "jmp {t}",
            t = in(reg) tramp,
            options(noreturn),
        );
    } else {
        // Path A: ELF is at its required physical address, no remap needed.
        let entry = loaded.entry;
        let stack = (loaded.stack_top - 128) & !15u64;
        asm!(
            "mov rsp, {stack}",
            "xor rbp, rbp",
            "jmp {entry}",
            stack = in(reg) stack,
            entry = in(reg) entry,
            options(noreturn),
        );
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

unsafe fn get_memory_map_key(bs: *mut BootServices) -> usize {
    let mut map_size: usize = 0;
    let mut map_key: usize = 0;
    let mut desc_size: usize = 0;
    let mut desc_ver: u32 = 0;
    ((*bs).get_memory_map)(
        &mut map_size,
        core::ptr::null_mut(),
        &mut map_key,
        &mut desc_size,
        &mut desc_ver,
    );
    map_size += 8 * desc_size;
    let mut buf = [0u8; 16384];
    if map_size > buf.len() {
        map_size = buf.len();
    }
    ((*bs).get_memory_map)(
        &mut map_size,
        buf.as_mut_ptr() as *mut MemoryDescriptor,
        &mut map_key,
        &mut desc_size,
        &mut desc_ver,
    );
    map_key
}

unsafe fn clear_fb() {
    let base = syscall::FB_BASE as *mut u32;
    let stride = syscall::FB_STRIDE as usize;
    let height = syscall::FB_HEIGHT as usize;
    let width = syscall::FB_WIDTH as usize;
    for row in 0..height {
        core::ptr::write_bytes(base.add(row * stride), 0x00, width);
    }
}

static mut GDT: [u64; 5] = [
    0x0000_0000_0000_0000,
    0x00AF_9A00_0000_FFFF,
    0x00AF_9200_0000_FFFF,
    0x00AF_FA00_0000_FFFF,
    0x00AF_F200_0000_FFFF,
];

#[repr(C, packed)]
struct Gdtr {
    limit: u16,
    base: u64,
}

unsafe fn setup_gdt() {
    let gdtr = Gdtr {
        limit: (core::mem::size_of_val(&GDT) - 1) as u16,
        base: GDT.as_ptr() as u64,
    };
    asm!(
        "lgdt [{gdtr}]",
        "mov ax, 0x10",
        "mov ds, ax",
        "mov es, ax",
        "mov fs, ax",
        "mov gs, ax",
        "mov ss, ax",
        gdtr = in(reg) &gdtr,
        out("ax") _,
        options(nostack, preserves_flags),
    );
}

unsafe fn print(con: *mut uefi::SimpleTextOutput, s: &str) {
    con_print(con, s);
}

unsafe fn print_u32(con: *mut uefi::SimpleTextOutput, prefix: &str, val: u32) {
    con_print(con, prefix);
    let mut digits = [0u8; 10];
    let mut n = val;
    let mut len = 0usize;
    if n == 0 {
        digits[0] = 0;
        len = 1;
    }
    while n > 0 {
        digits[len] = (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    let mut buf = [0u16; 12];
    for i in 0..len {
        buf[len - 1 - i] = b'0' as u16 + digits[i] as u16;
    }
    buf[len] = b'\r' as u16;
    buf[len + 1] = b'\n' as u16;
    buf[len + 2] = 0;
    (*con).print(&buf[..len + 3]);
}

#[panic_handler]
fn on_panic(_: &PanicInfo) -> ! {
    loop {
        unsafe {
            asm!("hlt", options(nomem, nostack));
        }
    }
}
