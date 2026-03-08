// kernel/src/uefi.rs — Raw UEFI type definitions (no external crate needed).
// Structs match the UEFI 2.10 specification layout exactly.

#![allow(dead_code)]

use core::ffi::c_void;

// ── Primitive aliases ──────────────────────────────────────────────────────────
pub type EfiStatus = usize;
pub type EfiHandle = *mut c_void;
pub type EfiPhysAddr = u64;
pub type Boolean = u8;

pub const EFI_SUCCESS: EfiStatus = 0;
pub const EFI_BUFFER_TOO_SMALL: EfiStatus = 0x8000_0000_0000_0005;
pub const EFI_NOT_FOUND: EfiStatus = 0x8000_0000_0000_000E;

// ── GUID ──────────────────────────────────────────────────────────────────────
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Guid {
    pub d1: u32,
    pub d2: u16,
    pub d3: u16,
    pub d4: [u8; 8],
}
impl Guid {
    pub const fn new(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> Self {
        Self { d1, d2, d3, d4 }
    }
}

// Well-known GUIDs
pub const GOP_GUID: Guid = Guid::new(
    0x9042_a9de,
    0x23dc,
    0x4a38,
    [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
);
pub const SIMPLE_FS_GUID: Guid = Guid::new(
    0x964e_5b22,
    0x6459,
    0x11d2,
    [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);
pub const FILE_INFO_GUID: Guid = Guid::new(
    0x0957_6e92,
    0x6d3f,
    0x11d2,
    [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);
pub const LOADED_IMAGE_GUID: Guid = Guid::new(
    0x5B1B_31A1,
    0x9562,
    0x11d2,
    [0x8E, 0x3F, 0x00, 0xA0, 0xC9, 0x69, 0x72, 0x3B],
);

// ── EFI_TABLE_HEADER ─────────────────────────────────────────────────────────
#[repr(C)]
pub struct TableHeader {
    pub signature: u64,
    pub revision: u32,
    pub hdr_size: u32,
    pub crc32: u32,
    pub _reserved: u32,
}

// ── EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL (minimal) ────────────────────────────────
#[repr(C)]
pub struct SimpleTextOutput {
    pub reset: usize,
    pub output_string: unsafe extern "efiapi" fn(*mut Self, *const u16) -> EfiStatus,
    // rest not needed
    _pad: [usize; 7],
}
impl SimpleTextOutput {
    pub fn print(&mut self, s: &[u16]) {
        unsafe {
            (self.output_string)(self, s.as_ptr());
        }
    }
}

// ── Memory map ────────────────────────────────────────────────────────────────
#[repr(C)]
pub struct MemoryDescriptor {
    pub mem_type: u32,
    pub _pad: u32,
    pub physical_start: EfiPhysAddr,
    pub virtual_start: u64,
    pub num_pages: u64,
    pub attribute: u64,
}
pub const EFI_CONVENTIONAL_MEMORY: u32 = 7;
pub const EFI_LOADER_DATA: u32 = 2;
pub const EFI_MEMORY_DESCRIPTOR_SIZE: usize = core::mem::size_of::<MemoryDescriptor>();

// AllocatePages type
pub const ALLOCATE_ADDRESS: u32 = 2; // allocate at exact physical address
pub const ALLOCATE_ANY: u32 = 0; // any free pages

// ── EFI_BOOT_SERVICES ────────────────────────────────────────────────────────
// Field layout matches the UEFI spec § 7 exactly (all 64-bit pointers / usizes).
#[repr(C)]
pub struct BootServices {
    pub hdr: TableHeader,   // 0x00 (24 bytes)
    pub raise_tpl: usize,   // 0x18
    pub restore_tpl: usize, // 0x20
    // ── Memory services ──────────────────────────────────────────────────────
    pub allocate_pages: unsafe extern "efiapi" fn(
        // 0x28
        alloc_type: u32,
        mem_type: u32,
        pages: usize,
        memory: *mut EfiPhysAddr,
    ) -> EfiStatus,
    pub free_pages: unsafe extern "efiapi" fn(
        // 0x30
        memory: EfiPhysAddr,
        pages: usize,
    ) -> EfiStatus,
    pub get_memory_map: unsafe extern "efiapi" fn(
        // 0x38
        map_size: *mut usize,
        map: *mut MemoryDescriptor,
        map_key: *mut usize,
        desc_size: *mut usize,
        desc_version: *mut u32,
    ) -> EfiStatus,
    pub allocate_pool: usize, // 0x40
    pub free_pool: usize,     // 0x48
    // ── Event & timer ────────────────────────────────────────────────────────
    pub create_event: usize,   // 0x50
    pub set_timer: usize,      // 0x58
    pub wait_for_event: usize, // 0x60
    pub signal_event: usize,   // 0x68
    pub close_event: usize,    // 0x70
    pub check_event: usize,    // 0x78
    // ── Protocol handler services ─────────────────────────────────────────────
    pub install_protocol_interface: usize,   // 0x80
    pub reinstall_protocol_interface: usize, // 0x88
    pub uninstall_protocol_interface: usize, // 0x90
    pub handle_protocol: usize,              // 0x98
    pub _reserved: usize,                    // 0xA0
    pub register_protocol_notify: usize,     // 0xA8
    pub locate_handle: usize,                // 0xB0
    pub locate_device_path: usize,           // 0xB8
    pub install_configuration_table: usize,  // 0xC0
    // ── Image services ────────────────────────────────────────────────────────
    pub load_image: usize,   // 0xC8
    pub start_image: usize,  // 0xD0
    pub exit: usize,         // 0xD8
    pub unload_image: usize, // 0xE0
    pub exit_boot_services: unsafe extern "efiapi" fn(
        // 0xE8
        image_handle: EfiHandle,
        map_key: usize,
    ) -> EfiStatus,
    // ── Misc ─────────────────────────────────────────────────────────────────
    pub get_next_monotonic_count: usize, // 0xF0
    pub stall: unsafe extern "efiapi" fn(microseconds: usize) -> EfiStatus, // 0xF8
    pub set_watchdog_timer: usize,       // 0x100
    // ── Driver support ────────────────────────────────────────────────────────
    pub connect_controller: usize,    // 0x108
    pub disconnect_controller: usize, // 0x110
    // ── Open/close protocol ───────────────────────────────────────────────────
    pub open_protocol: unsafe extern "efiapi" fn(
        // 0x118
        handle: EfiHandle,
        protocol: *const Guid,
        interface: *mut *mut c_void,
        agent: EfiHandle,
        controller: EfiHandle,
        attributes: u32,
    ) -> EfiStatus,
    pub close_protocol: usize,            // 0x120
    pub open_protocol_information: usize, // 0x128
    // ── Library services ─────────────────────────────────────────────────────
    pub protocols_per_handle: usize, // 0x130
    pub locate_handle_buffer: usize, // 0x138
    pub locate_protocol: unsafe extern "efiapi" fn(
        // 0x140
        protocol: *const Guid,
        registration: *mut c_void,
        interface: *mut *mut c_void,
    ) -> EfiStatus,
}

pub const OPEN_PROTOCOL_BY_HANDLE_PROTOCOL: u32 = 0x01;
pub const OPEN_PROTOCOL_GET_PROTOCOL: u32 = 0x02;

// ── EFI_RUNTIME_SERVICES ──────────────────────────────────────────────────────
#[repr(C)]
pub struct RuntimeServices {
    pub hdr: TableHeader,
    // Time services
    pub get_time: usize,
    pub set_time: usize,
    pub get_wakeup_time: usize,
    pub set_wakeup_time: usize,
    // Virtual memory
    pub set_virtual_address_map: usize,
    pub convert_pointer: usize,
    // Variable services
    pub get_variable: usize,
    pub get_next_variable_name: usize,
    pub set_variable: usize,
    // Misc
    pub get_next_high_monotonic_count: usize,
    pub reset_system: unsafe extern "efiapi" fn(
        reset_type: u32,
        status: EfiStatus,
        data_size: usize,
        reset_data: *const c_void,
    ),
}
pub const EFI_RESET_COLD: u32 = 0;
pub const EFI_RESET_WARM: u32 = 1;
pub const EFI_RESET_SHUTDOWN: u32 = 2;

// ── EFI_SYSTEM_TABLE ─────────────────────────────────────────────────────────
#[repr(C)]
pub struct SystemTable {
    pub hdr: TableHeader,
    pub firmware_vendor: *const u16,
    pub firmware_revision: u32,
    pub _pad0: u32,
    pub con_in_handle: EfiHandle,
    pub con_in: *mut c_void,
    pub con_out_handle: EfiHandle,
    pub con_out: *mut SimpleTextOutput,
    pub stderr_handle: EfiHandle,
    pub stderr: *mut SimpleTextOutput,
    pub runtime_services: *mut RuntimeServices,
    pub boot_services: *mut BootServices,
    pub num_config_entries: usize,
    pub config_table: *mut c_void,
}

// ── GOP ───────────────────────────────────────────────────────────────────────
#[repr(C)]
pub struct GopPixelBitmask {
    pub r: u32,
    pub g: u32,
    pub b: u32,
    pub reserved: u32,
}

#[repr(u32)]
#[derive(PartialEq)]
pub enum GopPixelFormat {
    RgbReserved8Bit = 0,
    BgrReserved8Bit = 1,
    BitMask = 2,
    BltOnly = 3,
}

#[repr(C)]
pub struct GopModeInfo {
    pub version: u32,
    pub h_resolution: u32,
    pub v_resolution: u32,
    pub pixel_format: GopPixelFormat,
    pub pixel_bitmask: GopPixelBitmask,
    pub pixels_per_scan_line: u32,
}

#[repr(C)]
pub struct GopMode {
    pub max_mode: u32,
    pub mode: u32,
    pub info: *const GopModeInfo,
    pub info_size: usize,
    pub frame_buffer_base: EfiPhysAddr,
    pub frame_buffer_size: usize,
}

#[repr(C)]
pub struct GraphicsOutput {
    pub query_mode: unsafe extern "efiapi" fn(
        this: *mut Self,
        mode_num: u32,
        info_size: *mut usize,
        info: *mut *const GopModeInfo,
    ) -> EfiStatus,
    pub set_mode: unsafe extern "efiapi" fn(this: *mut Self, mode_num: u32) -> EfiStatus,
    pub blt: usize,
    pub mode: *mut GopMode,
}

// ── Simple File System & File ─────────────────────────────────────────────────
#[repr(C)]
pub struct SimpleFileSystem {
    pub revision: u64,
    pub open_volume:
        unsafe extern "efiapi" fn(this: *mut Self, root: *mut *mut FileProtocol) -> EfiStatus,
}

// File open mode / attribute
pub const FILE_MODE_READ: u64 = 0x0000_0000_0000_0001;
pub const FILE_READ_ONLY: u64 = 0x0000_0000_0000_0001;

#[repr(C)]
pub struct FileProtocol {
    pub revision: u64,
    pub open: unsafe extern "efiapi" fn(
        this: *mut Self,
        new_handle: *mut *mut FileProtocol,
        file_name: *const u16,
        open_mode: u64,
        attributes: u64,
    ) -> EfiStatus,
    pub close: unsafe extern "efiapi" fn(this: *mut Self) -> EfiStatus,
    pub delete: usize,
    pub read: unsafe extern "efiapi" fn(
        this: *mut Self,
        buffer_size: *mut usize,
        buffer: *mut c_void,
    ) -> EfiStatus,
    pub write: usize,
    pub get_position: usize,
    pub set_position: usize,
    pub get_info: unsafe extern "efiapi" fn(
        this: *mut Self,
        info_type: *const Guid,
        buffer_size: *mut usize,
        buffer: *mut c_void,
    ) -> EfiStatus,
}

// EFI_FILE_INFO: fixed header is 80 bytes, followed by variable-length CHAR16 name.
#[repr(C)]
pub struct FileInfo {
    pub size: u64,
    pub file_size: u64,
    pub physical_size: u64,
    pub create_time: [u8; 16],
    pub last_access_time: [u8; 16],
    pub modification_time: [u8; 16],
    pub attribute: u64,
    // CHAR16 FileName[] follows, but we only need the fixed fields above (80 bytes)
}

// ── Helper: convert &str to UCS-2 (for file paths) ────────────────────────────
/// Fill `buf` with a null-terminated UCS-2 string.  Returns the filled slice.
pub fn str_to_ucs2<'a>(s: &str, buf: &'a mut [u16]) -> &'a [u16] {
    let mut i = 0;
    for ch in s.chars() {
        if i + 1 >= buf.len() {
            break;
        }
        buf[i] = ch as u16;
        i += 1;
    }
    buf[i] = 0;
    &buf[..=i]
}

// ── Helper: print a &str to the UEFI console ────────────────────────────────
pub unsafe fn con_print(con_out: *mut SimpleTextOutput, s: &str) {
    if con_out.is_null() {
        return;
    }
    let mut buf = [0u16; 256];
    let ucs = str_to_ucs2(s, &mut buf);
    (*con_out).print(ucs);
}
