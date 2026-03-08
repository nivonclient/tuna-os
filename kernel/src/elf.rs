// kernel/src/elf.rs — ELF64 loader with page-table remap + self-contained trampoline.
//
// When AllocateAddress fails (OVMF loaded us at the same physical address the
// ELF expects), we:
//   1. AllocateAnyPages for the ELF image.
//   2. Build page tables mapping [virt_base, virt_end) → new physical pages,
//      identity-mapping everything else 0–4 GiB.
//   3. Build a 2-page trampoline region (code + GDT + GDTR/IDTR in page 0,
//      IDT in page 1) at a physical address that sits outside the ELF virtual
//      range and is therefore identity-mapped in the new tables.
//   4. The trampoline machine code:
//        lgdt  [tramp_page + 0x140]   ← new GDT (same values, safe address)
//        lidt  [tramp_page + 0x14C]   ← new IDT  (handlers → halt-loop in page 0)
//        retfq                        ← reload CS=0x08 from new GDT
//        mov ds/es/ss, 0x10
//        mov cr3, <new_pml4>          ← activate new address space
//        mov rsp, <stack>             ← switch to ELF stack (mapped correctly)
//        xor rbp, rbp
//        jmp <entry>                  ← enter ELF
//   After step 4 the CPU runs entirely in the new address space with a valid
//   GDT, IDT, and stack.

#![allow(dead_code)]

use crate::{
    debug_print,
    uefi::{con_print, BootServices, EfiPhysAddr, SimpleTextOutput, EFI_SUCCESS},
};
use core::ptr;

// Helper to emit outb instruction sequence for a character
macro_rules! debug_out {
    ($c:expr) => {{
        // mov dx, 0x3F8
        wb!(0x66);
        wb!(0xBA);
        wb!(0xF8);
        wb!(0x03);
        // mov al, $c
        wb!(0xB0);
        wb!($c);
        // out dx, al
        wb!(0xEE);
    }};
}

pub const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
pub const ET_EXEC: u16 = 2;
pub const EM_X86_64: u16 = 62;
pub const PT_LOAD: u32 = 1;

#[repr(C, packed)]
pub struct Elf64Header {
    pub e_ident: [u8; 16],
    pub e_type: u16,
    pub e_machine: u16,
    pub e_version: u32,
    pub e_entry: u64,
    pub e_phoff: u64,
    pub e_shoff: u64,
    pub e_flags: u32,
    pub e_ehsize: u16,
    pub e_phentsize: u16,
    pub e_phnum: u16,
    pub e_shentsize: u16,
    pub e_shnum: u16,
    pub e_shstrndx: u16,
}

#[repr(C, packed)]
pub struct Elf64Phdr {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_paddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
    pub p_align: u64,
}

pub struct LoadedElf {
    pub entry: u64,
    pub load_base: u64,
    pub load_end: u64,
    pub stack_top: u64,
    /// Some(addr): jump here after ExitBootServices instead of to `entry`.
    /// The trampoline sets up GDT/IDT/CR3/RSP and jumps to `entry` itself.
    pub trampoline: u64,
}

#[inline]
const fn align_down(a: u64, n: u64) -> u64 {
    a & !(n - 1)
}
#[inline]
const fn align_up(a: u64, n: u64) -> u64 {
    (a + n - 1) & !(n - 1)
}
const PAGE: u64 = 0x1000;

// ── Debug helpers ─────────────────────────────────────────────────────────────
unsafe fn dbg(con: *mut SimpleTextOutput, s: &str) {
    con_print(con, "[elf] ");
    con_print(con, s);
    con_print(con, "\r\n");
}
unsafe fn dbg_hex(con: *mut SimpleTextOutput, label: &str, val: u64) {
    con_print(con, "[elf] ");
    con_print(con, label);
    let hex = b"0123456789ABCDEF";
    let mut buf = [0u16; 20];
    buf[0] = b'0' as u16;
    buf[1] = b'x' as u16;
    for i in 0..16 {
        buf[2 + i] = hex[((val >> (60 - i * 4)) & 0xF) as usize] as u16;
    }
    buf[18] = b'\r' as u16;
    buf[19] = b'\n' as u16;
    (*con).print(&buf[..20]);
}

// ── Packed phdr reader ────────────────────────────────────────────────────────
struct Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_filesz: u64,
    p_memsz: u64,
}

unsafe fn read_phdr(data: &[u8], phoff: usize, phentsz: usize, i: usize) -> Option<Phdr> {
    let off = phoff + i * phentsz;
    if off + phentsz > data.len() {
        return None;
    }
    let r = data[off..].as_ptr() as *const Elf64Phdr;
    Some(Phdr {
        p_type: ptr::read_unaligned(core::ptr::addr_of!((*r).p_type)),
        p_flags: ptr::read_unaligned(core::ptr::addr_of!((*r).p_flags)),
        p_offset: ptr::read_unaligned(core::ptr::addr_of!((*r).p_offset)),
        p_vaddr: ptr::read_unaligned(core::ptr::addr_of!((*r).p_vaddr)),
        p_filesz: ptr::read_unaligned(core::ptr::addr_of!((*r).p_filesz)),
        p_memsz: ptr::read_unaligned(core::ptr::addr_of!((*r).p_memsz)),
    })
}

pub fn is_valid_elf(data: &[u8]) -> bool {
    data.len() >= core::mem::size_of::<Elf64Header>()
        && data[0..4] == ELF_MAGIC
        && data[4] == 2
        && data[5] == 1
}

// ── Segment copier ────────────────────────────────────────────────────────────
unsafe fn copy_segments(
    data: &[u8],
    phoff: usize,
    phentsz: usize,
    phnum: usize,
    span_start: u64,
    phys: u64,
    total_pages: usize,
    con: *mut SimpleTextOutput,
) {
    for i in 0..phnum {
        let ph = match read_phdr(data, phoff, phentsz, i) {
            Some(p) => p,
            None => continue,
        };
        if ph.p_type != PT_LOAD || ph.p_filesz == 0 {
            continue;
        }
        let dst_off = (ph.p_vaddr - span_start) as usize;
        let src_off = ph.p_offset as usize;
        if src_off >= data.len() {
            continue;
        }
        let copy_len = (ph.p_filesz as usize).min(data.len() - src_off);
        if dst_off + copy_len > total_pages * PAGE as usize {
            continue;
        }
        let dst = (phys as usize + dst_off) as *mut u8;
        ptr::copy_nonoverlapping(data[src_off..].as_ptr(), dst, copy_len);
        dbg_hex(con, "  copied seg dst_off: ", dst_off as u64);
    }
}

// ── Page-table builder ────────────────────────────────────────────────────────
// See comment at top of file for layout.  Returns PML4 physical address or 0.
unsafe fn build_page_tables(
    bs: *mut BootServices,
    con: *mut SimpleTextOutput,
    virt_base: u64,
    phys_base: u64,
    size: u64,
) -> u64 {
    const PAGE: u64 = 0x1000;

    // ─────────────────────────────────────────────
    // Tính phạm vi ELF
    // ─────────────────────────────────────────────
    let pd_lo = (virt_base >> 21) as usize & 0x1FF;
    let pd_hi = ((virt_base + size - 1) >> 21) as usize & 0x1FF;
    let n_pts = pd_hi - pd_lo + 1;

    // Cấu trúc:
    //  PML4 (1)
    //  PDPT (1)
    //  PD   (1)
    //  PTs  (n_pts)
    let total_pages = 3 + n_pts;

    let mut mem: EfiPhysAddr = 0;
    if ((*bs).allocate_pages)(0, 2, total_pages, &mut mem) != EFI_SUCCESS {
        dbg(con, "PT alloc failed");
        return 0;
    }

    core::ptr::write_bytes(mem as *mut u8, 0, total_pages * 0x1000);
    dbg_hex(con, "PT mem: ", mem);

    let pml4 = mem as *mut u64;
    let pdpt = (mem + 0x1000) as *mut u64;
    let pd = (mem + 0x2000) as *mut u64;

    // ─────────────────────────────────────────────
    // 1) Identity map toàn bộ 512 GiB bằng 1GiB pages
    // ─────────────────────────────────────────────
    for i in 0usize..512 {
        *pdpt.add(i) = ((i as u64) << 30) | 0x83; // 1GiB huge page
    }

    // PML4[0] → PDPT
    *pml4 = (mem + 0x1000) | 0x3;

    // ─────────────────────────────────────────────
    // 2) Override PDPT[0] để chi tiết hóa 0–1GiB
    // ─────────────────────────────────────────────
    *pdpt = (mem + 0x2000) | 0x3;

    // ─────────────────────────────────────────────
    // 3) Trong 0–1GiB: identity map mặc định 2MiB
    // ─────────────────────────────────────────────
    for i in 0usize..512 {
        *pd.add(i) = ((i as u64) << 21) | 0x83; // 2MiB identity
    }

    // ─────────────────────────────────────────────
    // 4) Override các vùng ELF bằng 4KiB pages
    // ─────────────────────────────────────────────
    for pd_i in pd_lo..=pd_hi {
        let slot = pd_i - pd_lo;
        let pt_phys = mem + 0x3000 + (slot as u64) * 0x1000;

        *pd.add(pd_i) = pt_phys | 0x3;

        let pt = pt_phys as *mut u64;
        let win = (pd_i as u64) << 21;

        for pt_i in 0usize..512 {
            let virt = win + ((pt_i as u64) << 12);

            let phys = if virt >= virt_base && virt < virt_base + size {
                phys_base + (virt - virt_base)
            } else {
                virt
            };

            *pt.add(pt_i) = phys | 0x3;
        }
    }

    mem
}

// ── Trampoline builder ────────────────────────────────────────────────────────
//
// Page layout (2 pages = 8 KiB):
//
//  Page 0 — code, GDT, GDTR/IDTR pointers, halt-loop
//  ┌──────────────────────────────────────────────────┐
//  │ 0x000 – 0x0FF  machine-code stub  (≈90 bytes)   │
//  │ 0x100 – 0x127  GDT (5 × 8 bytes)                │
//  │ 0x140 – 0x149  GDTR (limit u16 + base u64)       │
//  │ 0x14C – 0x155  IDTR (limit u16 + base u64)       │
//  │ 0x160 – 0x163  halt-loop: cli; hlt; jmp -4       │
//  └──────────────────────────────────────────────────┘
//  Page 1 — IDT (256 × 16 = 4096 bytes)
//
// Machine-code stub sequence (all physical addresses embedded as immediates):
//   cli
//   mov rax, &GDTR  ;  lgdt [rax]
//   mov rax, &IDTR  ;  lidt [rax]
//   push 0x08       ;  push <continue_rip>  ;  retfq     ← reload CS
//   mov ax,0x10     ;  mov ds/es/ss, ax                  ← reload data segs
//   mov rax, cr3    ;  mov cr3, rax                      ← switch address space
//   mov rsp, stack  ;  xor rbp,rbp
//   mov rax, entry  ;  jmp rax
//
// The trampoline page is at a physical address outside the ELF virtual range,
// so it falls in a 2-MiB identity huge-page slot in our new tables.
// GDT, IDT, and halt-loop handlers are all reachable after the CR3 switch.
unsafe fn build_trampoline(
    bs: *mut BootServices,
    con: *mut SimpleTextOutput,
    cr3: u64,
    stack: u64,
    entry: u64,
) -> u64 {
    let mut mem: EfiPhysAddr = 0;
    if ((*bs).allocate_pages)(0, 1, 2, &mut mem) != EFI_SUCCESS {
        dbg(con, "trampoline alloc failed");
        return 0;
    }

    ptr::write_bytes(mem as *mut u8, 0, 0x2000);
    let p = mem as *mut u8;

    // ── GDT @ tramp+0x100 ────────────────────────────────────────────────────
    let gdt_base = mem + 0x100;
    let gdt: [u64; 5] = [
        0x0000_0000_0000_0000,
        0x00AF_9A00_0000_FFFF, // 0x08 kernel code  (L=1 D=0 P=1 DPL=0)
        0x00AF_9200_0000_FFFF, // 0x10 kernel data
        0x00AF_FA00_0000_FFFF, // 0x18 user code
        0x00AF_F200_0000_FFFF, // 0x20 user data
    ];
    ptr::copy_nonoverlapping(gdt.as_ptr() as *const u8, p.add(0x100), 40);

    // GDTR @ tramp+0x140
    let gdtr_addr = mem + 0x140;
    *(p.add(0x140) as *mut u16) = 0x27; // limit = 5*8-1
    *(p.add(0x142) as *mut u64) = gdt_base;

    // ── Halt loop @ tramp+0x160  (cli ; hlt ; jmp -4) ────────────────────────
    let halt_addr = mem + 0x160;
    p.add(0x160).write(0xFA); // cli
    p.add(0x161).write(0xF4); // hlt
    p.add(0x162).write(0xEB); // jmp rel8
    p.add(0x163).write(0xFC); // -4

    // ── IDT @ tramp+0x1000  (256 × 16 B) ─────────────────────────────────────
    let idt_base = mem + 0x1000;
    for i in 0usize..256 {
        let e = p.add(0x1000 + i * 16);
        *(e as *mut u16) = (halt_addr & 0xFFFF) as u16;
        *(e.add(2) as *mut u16) = 0x08; // CS
        *(e.add(4) as *mut u8) = 0; // IST
        *(e.add(5) as *mut u8) = 0x8E; // P=1 DPL=0 INT gate
        *(e.add(6) as *mut u16) = ((halt_addr >> 16) & 0xFFFF) as u16;
        *(e.add(8) as *mut u32) = (halt_addr >> 32) as u32;
        *(e.add(12) as *mut u32) = 0;
    }

    // IDTR @ tramp+0x14C
    let idtr_addr = mem + 0x14C;
    *(p.add(0x14C) as *mut u16) = 0x0FFF; // limit = 256*16-1
    *(p.add(0x14E) as *mut u64) = idt_base;

    // ── Rust-side diagnostic dump ─────────────────────────────────────────────
    dbg_hex(con, "  tramp_page:       ", mem);
    dbg_hex(con, "  gdt_base:         ", gdt_base);
    dbg_hex(con, "  gdtr_addr:        ", gdtr_addr);
    dbg_hex(
        con,
        "    gdtr.limit:     ",
        *(p.add(0x140) as *const u16) as u64,
    );
    dbg_hex(con, "    gdtr.base:      ", *(p.add(0x142) as *const u64));
    dbg_hex(con, "  idt_base:         ", idt_base);
    dbg_hex(
        con,
        "    idtr.limit:     ",
        *(p.add(0x14C) as *const u16) as u64,
    );
    dbg_hex(con, "    idtr.base:      ", *(p.add(0x14E) as *const u64));
    dbg_hex(con, "  halt_addr:        ", halt_addr);
    dbg_hex(con, "  cr3:              ", cr3);
    dbg_hex(con, "  stack:            ", stack);
    dbg_hex(con, "  entry:            ", entry);

    // ── MACHINE CODE ─────────────────────────────────────────────────────────
    //
    // Checkpoints use serial_force! — a 7-byte, ZERO-STACK, NO-POLL write to
    // COM1 (port 0x3F8).  It clobbers rdx and the low byte of rax, but those
    // are scratch registers in this trampoline anyway.
    //
    //   66 BA F8 03   mov dx, 0x03F8
    //   B0 NN         mov al, 'N'
    //   EE            out dx, al           ← QEMU always accepts; no FIFO wait
    //
    // This is intentionally non-polling because:
    //   • polling requires push/pop rax/rdx → uses RSP → if RSP is bad, #SS
    //     → double fault → triple fault → silent QEMU exit (what we saw before)
    //   • in QEMU the UART transmit register is never actually full, so the
    //     byte appears whether or not we poll LSR first
    //
    // Checkpoints (expect on serial in order):
    //   '0' — jmp landed; first byte of trampoline executed
    //           NOT seen → jmp address wrong, or page not executable in
    //           UEFI's current page tables (check UEFI CR3, not the new one)
    //   '1' — cli completed
    //   '2' — lgdt completed (GDTR loaded from tramp+0x140)
    //   '3' — lidt completed (IDTR loaded from tramp+0x14C)
    //   '4' — retfq completed; CS=0x08 from our GDT
    //           NOT seen after '3' → retfq faulted; most likely cause:
    //             (a) GDT descriptor 0x08 is malformed — check bytes at
    //                 tramp+0x108 (should be AF 9A 00 00 00 00 FF FF 00 AF)
    //             (b) RSP was corrupt before the two pushes; unlikely since
    //                 main.rs switched to KSTACK before jumping here
    //   '5' — DS/ES/SS=0x10 reloaded
    //   '6' — CR3 switched to new page tables
    //           NOT seen after '5' → trampoline page NOT identity-mapped in
    //           the new tables; the mov cr3 instruction itself is fine but the
    //           NEXT instruction fetch (#6 write) page-faults and the IDT
    //           handler at halt_addr is also unreachable → triple fault
    //   '7' — RSP switched to ELF stack (stack_virt)
    //           NOT seen after '6' → mov rsp itself cannot fault, but the
    //           '7' write uses rax/rdx which are still valid; this should
    //           always appear if '6' appeared
    //   '8' — about to jmp to entry point
    //           All 8 seen but ELF hangs → bug in the ELF itself

    let mut o = 0usize;

    macro_rules! wb {
        ($b:expr) => {{
            p.add(o).write($b as u8);
            o += 1;
        }};
    }
    macro_rules! w64 {
        ($v:expr) => {{
            let bytes = ($v as u64).to_le_bytes();
            ptr::copy_nonoverlapping(bytes.as_ptr(), p.add(o), 8);
            o += 8;
        }};
    }

    // serial_force!(c) — 7 bytes, zero stack, zero poll.
    // Encodes: mov dx,0x3F8 ; mov al,c ; out dx,al
    macro_rules! serial_force {
        ($c:expr) => {{
            wb!(0x66);
            wb!(0xBA);
            wb!(0xF8);
            wb!(0x03); // mov dx, 0x3F8
            wb!(0xB0);
            wb!($c as u8); // mov al, c
            wb!(0xEE); // out dx, al
        }};
    }

    // ── '0': trampoline reached (before cli) ─────────────────────────────────
    // This is the very first instruction at tramp_page+0.  If it does not
    // appear, the CPU never executed from this address.  Check:
    //   • Is tramp_page identity-mapped in UEFI's CURRENT CR3?
    //     UEFI maps all EfiLoaderCode/Data pages; tramp was allocated as
    //     EfiLoaderCode (type 1) so it MUST be present.
    //   • Did main.rs jmp to the correct address?
    //     The "about to jump" serial print shows 0x1E4A4000 and the first
    //     byte dump confirms FA is there.  If these match, the jmp is right.
    //   • Did a post-ExitBootServices UEFI call (con_print) corrupt RSP or CS?
    //     Remove the print("Jumping...") call in main.rs if present — calling
    //     boot-services protocols after ExitBootServices is undefined behaviour.
    serial_force!(b'0');

    // ── '1': cli ─────────────────────────────────────────────────────────────
    wb!(0xFA); // cli
    serial_force!(b'1');

    // ── '2': lgdt ────────────────────────────────────────────────────────────
    // Load our own GDTR.  gdtr_addr is on the same trampoline page so it is
    // identity-mapped in both old and new tables.
    wb!(0x48);
    wb!(0xB8);
    w64!(gdtr_addr); // mov rax, gdtr_addr
    wb!(0x0F);
    wb!(0x01);
    wb!(0x10); // lgdt [rax]
    serial_force!(b'2');

    // ── '3': lidt ────────────────────────────────────────────────────────────
    wb!(0x48);
    wb!(0xB8);
    w64!(idtr_addr); // mov rax, idtr_addr
    wb!(0x0F);
    wb!(0x01);
    wb!(0x18); // lidt [rax]
    serial_force!(b'3');

    // ── '4': retfq — reload CS=0x08 ──────────────────────────────────────────
    // Stack before retfq (RSP grows downward):
    //   [RSP+0] = continue_real   (popped into RIP)
    //   [RSP+8] = 0x08            (popped into CS)
    // RSP comes from KSTACK (set in main.rs before the jmp here) so the
    // two pushes below are to valid, writable, identity-mapped memory.
    wb!(0x6A);
    wb!(0x08); // push 0x08   (CS, sign-extended to 64 bits)
    wb!(0x48);
    wb!(0xB8); // mov rax, <continue_real>  — patched below
    let continue_patch = o;
    w64!(0u64); // placeholder
    wb!(0x50); // push rax   (RIP = continue_real)
    wb!(0x48);
    wb!(0xCB); // retfq  (REX.W + CB)

    // ── continue: CS=0x08 is now live ────────────────────────────────────────
    let continue_real = mem + o as u64;
    serial_force!(b'4');

    // ── '5': reload data segments ────────────────────────────────────────────
    wb!(0x66);
    wb!(0xB8);
    wb!(0x10);
    wb!(0x00); // mov ax, 0x10
    wb!(0x8E);
    wb!(0xD8); // mov ds, ax
    wb!(0x8E);
    wb!(0xC0); // mov es, ax
    wb!(0x8E);
    wb!(0xD0); // mov ss, ax
    serial_force!(b'5');

    // ── '6': switch CR3 ──────────────────────────────────────────────────────
    // The trampoline page (tramp_phys) must be identity-mapped in the NEW
    // page tables.  Our build_page_tables puts 2 MiB identity huge-pages in
    // PD[0x00..0x01] covering 0–1 GiB; tramp_phys ≈ 484 MiB, well within
    // PD[0xF2], so it is covered.  If '6' does not appear after '5', that
    // covering huge-page was accidentally overwritten by a PT for the ELF range.
    // Verify: (tramp_phys >> 21) must NOT be in [pd_lo, pd_hi] of the ELF.
    wb!(0x48);
    wb!(0xB8);
    w64!(cr3); // mov rax, new_cr3
    wb!(0x0F);
    wb!(0x22);
    wb!(0xD8); // mov cr3, rax
    serial_force!(b'6');

    // ── '7': switch stack ────────────────────────────────────────────────────
    // stack_virt must be mapped+writable in the new tables.
    // It is the top of the ELF BSS/stack page which IS covered by the remapped
    // 4KiB PTs in build_page_tables.
    wb!(0x48);
    wb!(0xBC);
    w64!(stack); // mov rsp, stack_virt
    serial_force!(b'7');

    // ── '8': jump to entry ───────────────────────────────────────────────────
    wb!(0x48);
    wb!(0x31);
    wb!(0xED); // xor rbp, rbp
    wb!(0x48);
    wb!(0xB8);
    w64!(entry); // mov rax, entry
    serial_force!(b'8');
    wb!(0xFF);
    wb!(0xE0); // jmp rax

    // ── Patch continue_real into the retfq slot ───────────────────────────────
    *(p.add(continue_patch) as *mut u64) = continue_real;

    // ── Final Rust-side dump ──────────────────────────────────────────────────
    dbg_hex(con, "trampoline phys:    ", mem);
    dbg_hex(con, "  continue_real:    ", continue_real);
    dbg_hex(con, "  total code bytes: ", o as u64);

    // Dump first 48 bytes of emitted code as hex for offline disassembly.
    // Cross-check: byte 0 should be 66 (serial_force prefix), not FA (cli).
    // cli moves to byte 7 (after the '0' serial_force).
    dbg(con, "  first 48 code bytes (8 per line):");
    {
        let hex = b"0123456789ABCDEF";
        let mut buf = [0u16; 64];
        let dump = o.min(48);
        for chunk_start in (0..dump).step_by(8) {
            let chunk_end = (chunk_start + 8).min(dump);
            let mut bi = 0usize;
            for i in chunk_start..chunk_end {
                let byte = *p.add(i);
                buf[bi] = hex[(byte >> 4) as usize] as u16;
                buf[bi + 1] = hex[(byte & 0xF) as usize] as u16;
                buf[bi + 2] = b' ' as u16;
                bi += 3;
            }
            buf[bi] = b'\r' as u16;
            buf[bi + 1] = b'\n' as u16;
            buf[bi + 2] = 0;
            (*con).print(&buf[..bi + 3]);
        }
    }

    mem
}

// ── Public entry point ────────────────────────────────────────────────────────
pub unsafe fn load_elf(
    data: &[u8],
    bs: *mut BootServices,
    con: *mut SimpleTextOutput,
) -> Option<LoadedElf> {
    dbg(con, "=== load_elf start ===");
    dbg_hex(con, "data len: ", data.len() as u64);

    if !is_valid_elf(data) {
        dbg(con, "FAIL: bad ELF magic");
        return None;
    }
    dbg(con, "ELF magic OK");

    let hdr = data.as_ptr() as *const Elf64Header;
    let e_machine = ptr::read_unaligned(core::ptr::addr_of!((*hdr).e_machine));
    let e_entry = ptr::read_unaligned(core::ptr::addr_of!((*hdr).e_entry));
    let e_phoff = ptr::read_unaligned(core::ptr::addr_of!((*hdr).e_phoff)) as usize;
    let e_phnum = ptr::read_unaligned(core::ptr::addr_of!((*hdr).e_phnum)) as usize;
    let e_phentsz = ptr::read_unaligned(core::ptr::addr_of!((*hdr).e_phentsize)) as usize;

    dbg_hex(con, "e_machine:   ", e_machine as u64);
    dbg_hex(con, "e_entry:     ", e_entry);
    dbg_hex(con, "e_phnum:     ", e_phnum as u64);

    if e_machine != EM_X86_64 {
        dbg(con, "FAIL: not x86_64");
        return None;
    }
    if e_entry == 0 {
        dbg(con, "FAIL: zero entry");
        return None;
    }
    if e_phentsz < core::mem::size_of::<Elf64Phdr>() {
        dbg(con, "FAIL: phentsize too small");
        return None;
    }

    // ── Pass 1: virtual span ──────────────────────────────────────────────────
    let mut span_start: u64 = u64::MAX;
    let mut span_end: u64 = 0;
    let mut rw_top: u64 = 0;

    for i in 0..e_phnum {
        let ph = match read_phdr(data, e_phoff, e_phentsz, i) {
            Some(p) => p,
            None => continue,
        };
        if ph.p_type != PT_LOAD || ph.p_memsz == 0 {
            continue;
        }
        let base = align_down(ph.p_vaddr, PAGE);
        let end = align_up(ph.p_vaddr + ph.p_memsz, PAGE);
        dbg_hex(con, "PT_LOAD vaddr:  ", ph.p_vaddr);
        dbg_hex(con, "        memsz:  ", ph.p_memsz);
        dbg_hex(con, "        filesz: ", ph.p_filesz);
        dbg_hex(con, "        flags:  ", ph.p_flags as u64);
        if base < span_start {
            span_start = base;
        }
        if end > span_end {
            span_end = end;
        }
        if ph.p_flags & 0x2 != 0 && end > rw_top {
            rw_top = end;
        }
    }
    dbg_hex(con, "span_start: ", span_start);
    dbg_hex(con, "span_end:   ", span_end);
    if span_start == u64::MAX || span_end <= span_start {
        dbg(con, "FAIL: no PT_LOAD segments");
        return None;
    }

    span_end += PAGE;

    let size = span_end - span_start;
    let total_pages = (size / PAGE) as usize;
    let stack_virt = span_end - 16;
    dbg_hex(con, "total_pages: ", total_pages as u64);
    dbg_hex(con, "stack_virt:  ", stack_virt);

    // ── Path A: AllocateAddress ───────────────────────────────────────────────
    let mut phys: EfiPhysAddr = span_start;
    let st = ((*bs).allocate_pages)(2, 2, total_pages, &mut phys);
    dbg_hex(con, "AllocateAddress status: ", st as u64);

    if st == EFI_SUCCESS {
        dbg(con, "Path A: fixed-address OK");
        ptr::write_bytes(phys as *mut u8, 0, total_pages * PAGE as usize);
        copy_segments(
            data,
            e_phoff,
            e_phentsz,
            e_phnum,
            span_start,
            phys,
            total_pages,
            con,
        );
        dbg(con, "=== load_elf OK (direct) ===");
        return Some(LoadedElf {
            entry: e_entry,
            load_base: span_start,
            load_end: span_end,
            stack_top: if rw_top > 0 { rw_top } else { span_end },
            trampoline: 0,
        });
    }

    // ── Path B: AnyPages + page-table remap + self-contained trampoline ───────
    dbg(con, "Path B: AnyPages + remap + trampoline");
    phys = 0;
    let st2 = ((*bs).allocate_pages)(0, 2, total_pages, &mut phys);
    dbg_hex(con, "AnyPages status: ", st2 as u64);
    dbg_hex(con, "AnyPages phys:   ", phys);
    if st2 != EFI_SUCCESS {
        dbg(con, "FAIL: out of memory");
        return None;
    }

    ptr::write_bytes(phys as *mut u8, 0, total_pages * PAGE as usize);
    copy_segments(
        data,
        e_phoff,
        e_phentsz,
        e_phnum,
        span_start,
        phys,
        total_pages,
        con,
    );
    dbg(con, "ELF segments written to physical memory");

    let cr3 = build_page_tables(bs, con, span_start, phys, size);
    if cr3 == 0 {
        dbg(con, "FAIL: page-table build failed");
        return None;
    }
    dbg_hex(con, "new CR3: ", cr3);

    // Build the trampoline AFTER page tables so we know cr3 / stack_virt / entry.
    let tramp = build_trampoline(bs, con, cr3, stack_virt, e_entry);
    dbg_hex(con, "tramp ", tramp);
    dbg(con, "=== load_elf OK (trampoline path) ===");
    if tramp == 0 {
        dbg(con, "FAIL: trampoline build failed");
        return None;
    }

    dbg(con, "=== load_elf OK (trampoline path) ===");
    Some(LoadedElf {
        entry: e_entry,
        load_base: span_start,
        load_end: span_end,
        stack_top: if rw_top > 0 { rw_top } else { span_end },
        trampoline: tramp,
    })
}
