// kernel/src/boot_params.rs — shared between kernel (writes) and userland (reads).
// Placed at physical address 0x3FF000 (the page just below the ELF at 0x400000).
// The kernel allocates this page before ExitBootServices and fills it in.
// The userland reads it directly without any syscall.

pub const BOOT_PARAMS_ADDR: u64 = 0x3FF000;
pub const BOOT_PARAMS_MAGIC: u64 = 0x54554E41_4F530001; // "TUNAOS\0\1"

#[repr(C)]
pub struct BootParams {
    pub magic: u64,     // BOOT_PARAMS_MAGIC — validity check
    pub fb_base: u64,   // physical address of linear framebuffer
    pub fb_width: u32,  // pixels per row
    pub fb_height: u32, // rows
    pub fb_stride: u32, // pixels per scanline (may be > fb_width)
    pub fb_is_bgr: u32, // 1 = BGR hardware, 0 = RGB hardware
}
