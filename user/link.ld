ENTRY(_start)

PHDRS
{
    text PT_LOAD FLAGS(5);   /* R-X: code + rodata */
    data PT_LOAD FLAGS(6);   /* RW-: data + bss + stack */
}

SECTIONS
{
    . = 0x400000;

    /* _start MUST be the very first thing so e_entry == 0x400000. */
    .text.entry : {
        KEEP(*(.text.entry))
    } :text

    .text : {
        *(.text .text.*)
    } :text

    . = ALIGN(0x1000);

    .rodata : {
        *(.rodata .rodata.*)
    } :text

    . = ALIGN(0x1000);

    /* ── Data segment (RW-) ─────────────────────────────────────── */

    .data : {
        *(.data .data.*)
        *(.got .got.*)
        *(.got.plt)
    } :data

    . = ALIGN(0x1000);

    .bss (NOLOAD) : {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    } :data

    . = ALIGN(0x1000);

    /* Stack placed ABOVE heap/BSS so the kernel's rw_top calculation
       puts RSP here, not into the allocator's memory. */
    .stack (NOLOAD) : {
        __stack_bottom = .;
        . += 0x10000;       /* 64 KiB */
        __stack_top    = .;
    } :data

    __end = .;

    /DISCARD/ : {
        *(.comment)
        *(.eh_frame .eh_frame_hdr)
        *(.note .note.*)
        *(.dynamic)
        *(.dynsym .dynstr)
        *(.rela.* .rel.*)
        *(.plt)
        *(.interp)
    }
}
