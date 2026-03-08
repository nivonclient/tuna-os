// kernel/src/loader.rs — Read desktop.elf from the EFI System Partition.

use core::ffi::c_void;

use crate::uefi::{
    con_print, BootServices, EfiHandle, EfiPhysAddr, EfiStatus, FileInfo, FileProtocol, Guid,
    SimpleFileSystem, SimpleTextOutput, SystemTable, EFI_SUCCESS, FILE_INFO_GUID, FILE_MODE_READ,
    LOADED_IMAGE_GUID, SIMPLE_FS_GUID,
};

// ── Minimal LoadedImageProtocol ───────────────────────────────────────────────
#[repr(C)]
struct LoadedImageProtocol {
    revision: u32,
    parent_handle: EfiHandle,
    system_table: *mut SystemTable,
    device_handle: EfiHandle,
    _rest: [u8; 120],
}

// ── BootServices function pointer offsets (UEFI 2.x spec) ────────────────────
// Verified against the BootServices struct in uefi.rs:
//   handle_protocol      @ 0x098  (was already correct)
//   locate_handle_buffer @ 0x138  (was WRONG as 0x150 — caused the crash)
//   free_pool            @ 0x048  (correct)

type HandleProtocolFn =
    unsafe extern "efiapi" fn(EfiHandle, *const Guid, *mut *mut c_void) -> EfiStatus;
type LocateHandleBufferFn = unsafe extern "efiapi" fn(
    u32,
    *const Guid,
    *mut c_void,
    *mut usize,
    *mut *mut EfiHandle,
) -> EfiStatus;
type FreePoolFn = unsafe extern "efiapi" fn(*mut c_void) -> EfiStatus;

unsafe fn handle_protocol_fn(bs: *mut BootServices) -> HandleProtocolFn {
    core::mem::transmute(*((bs as *const u8).add(0x098) as *const usize))
}
unsafe fn locate_handle_buffer_fn(bs: *mut BootServices) -> LocateHandleBufferFn {
    core::mem::transmute(*((bs as *const u8).add(0x138) as *const usize))
}
unsafe fn free_pool_fn(bs: *mut BootServices) -> FreePoolFn {
    core::mem::transmute(*((bs as *const u8).add(0x048) as *const usize))
}

// ── Debug helpers ─────────────────────────────────────────────────────────────
unsafe fn dbg(con: *mut SimpleTextOutput, s: &str) {
    con_print(con, "[loader] ");
    con_print(con, s);
    con_print(con, "\r\n");
}

unsafe fn dbg_hex(con: *mut SimpleTextOutput, label: &str, val: u64) {
    con_print(con, "[loader] ");
    con_print(con, label);
    let hex = b"0123456789ABCDEF";
    let mut buf = [0u16; 22];
    buf[0] = b'0' as u16;
    buf[1] = b'x' as u16;
    for i in 0..16 {
        buf[2 + i] = hex[((val >> (60 - i * 4)) & 0xF) as usize] as u16;
    }
    buf[18] = b'\r' as u16;
    buf[19] = b'\n' as u16;
    buf[20] = 0;
    (*con).print(&buf[..21]);
}

// ── UCS-2 helper ─────────────────────────────────────────────────────────────
fn ucs2(s: &str, buf: &mut [u16; 64]) -> *const u16 {
    let mut i = 0usize;
    for ch in s.chars() {
        if i + 1 >= buf.len() {
            break;
        }
        buf[i] = ch as u16;
        i += 1;
    }
    buf[i] = 0;
    buf.as_ptr()
}

// ── Get SFS on a handle via HandleProtocol ────────────────────────────────────
unsafe fn get_sfs(bs: *mut BootServices, handle: EfiHandle) -> Option<*mut SimpleFileSystem> {
    let mut ptr: *mut c_void = core::ptr::null_mut();
    let st = handle_protocol_fn(bs)(handle, &SIMPLE_FS_GUID as *const Guid, &mut ptr);
    if st == EFI_SUCCESS && !ptr.is_null() {
        Some(ptr as *mut SimpleFileSystem)
    } else {
        None
    }
}

// ── Try to find desktop.elf on one SFS volume ─────────────────────────────────
unsafe fn try_volume(
    con: *mut SimpleTextOutput,
    sfs: *mut SimpleFileSystem,
    label: u64,
) -> Option<(*mut FileProtocol, usize)> {
    dbg_hex(con, "  try_volume handle=", label);

    let mut root: *mut FileProtocol = core::ptr::null_mut();
    let st = ((*sfs).open_volume)(sfs, &mut root);
    dbg_hex(con, "    open_volume: ", st as u64);
    if st != EFI_SUCCESS || root.is_null() {
        return None;
    }

    let candidates: &[&str] = &["\\desktop.elf", "desktop.elf", "\\EFI\\BOOT\\desktop.elf"];

    for &path in candidates {
        con_print(con, "[loader]     open: ");
        con_print(con, path);
        con_print(con, " -> ");

        let mut pbuf = [0u16; 64];
        let pptr = ucs2(path, &mut pbuf);

        let mut fh: *mut FileProtocol = core::ptr::null_mut();
        let st = ((*root).open)(root, &mut fh, pptr, FILE_MODE_READ, 0);

        // Print status inline
        let hex = b"0123456789ABCDEF";
        let mut sbuf = [0u16; 20];
        sbuf[0] = b'0' as u16;
        sbuf[1] = b'x' as u16;
        for i in 0..16 {
            sbuf[2 + i] = hex[((st as u64 >> (60 - i * 4)) & 0xF) as usize] as u16;
        }
        sbuf[18] = b'\r' as u16;
        sbuf[19] = b'\n' as u16;
        (*con).print(&sbuf);

        if st != EFI_SUCCESS || fh.is_null() {
            continue;
        }

        // Get file size
        let mut info_buf = [0u8; 256];
        let mut info_size = 256usize;
        let st2 = ((*fh).get_info)(
            fh,
            &FILE_INFO_GUID as *const Guid,
            &mut info_size,
            info_buf.as_mut_ptr() as *mut c_void,
        );
        if st2 != EFI_SUCCESS {
            ((*fh).close)(fh);
            continue;
        }

        let fi = &*(info_buf.as_ptr() as *const FileInfo);
        let size = fi.file_size as usize;
        dbg_hex(con, "    file_size: ", size as u64);
        if size == 0 {
            ((*fh).close)(fh);
            continue;
        }

        dbg(con, "    FOUND!");
        ((*root).close)(root);
        return Some((fh, size));
    }

    ((*root).close)(root);
    None
}

// ── Public API ────────────────────────────────────────────────────────────────
pub unsafe fn read_desktop_elf(
    bs: *mut BootServices,
    image_handle: EfiHandle,
    con: *mut SimpleTextOutput,
) -> Option<(*mut u8, usize)> {
    dbg(con, "=== read_desktop_elf ===");

    // ── Get boot device handle ────────────────────────────────────────────────
    let mut boot_device: EfiHandle = core::ptr::null_mut();
    {
        let mut lip_raw: *mut c_void = core::ptr::null_mut();
        let st = handle_protocol_fn(bs)(
            image_handle,
            &LOADED_IMAGE_GUID as *const Guid,
            &mut lip_raw,
        );
        dbg_hex(con, "LoadedImage status: ", st as u64);
        if st == EFI_SUCCESS && !lip_raw.is_null() {
            let lip = &*(lip_raw as *const LoadedImageProtocol);
            boot_device = lip.device_handle;
            dbg_hex(con, "boot_device: ", boot_device as u64);
        }
    }

    // ── Scan ALL SFS handles (boot device is the disk, SFS is on partition) ───
    // We do NOT skip the boot device — it might differ from what LocateHandleBuffer
    // returns. We try boot device first, then every handle from the buffer.
    let (file, file_size) = 'found: {
        // Try boot device first (unlikely to have SFS directly, but try anyway)
        if !boot_device.is_null() {
            if let Some(sfs) = get_sfs(bs, boot_device) {
                dbg(con, "boot device has SFS, trying...");
                if let Some(r) = try_volume(con, sfs, boot_device as u64) {
                    break 'found r;
                }
            } else {
                dbg(
                    con,
                    "boot device has no SFS (expected — it is the disk handle)",
                );
            }
        }

        // LocateHandleBuffer @ 0x138 — THIS WAS THE CRASH (was 0x150 before)
        dbg(con, "calling LocateHandleBuffer @ 0x138...");
        let mut count: usize = 0;
        let mut handles: *mut EfiHandle = core::ptr::null_mut();
        let st = locate_handle_buffer_fn(bs)(
            2, // ByProtocol
            &SIMPLE_FS_GUID as *const Guid,
            core::ptr::null_mut(), // SearchKey = NULL for ByProtocol
            &mut count,
            &mut handles,
        );
        dbg_hex(con, "LocateHandleBuffer status: ", st as u64);
        dbg_hex(con, "SFS handle count: ", count as u64);

        if st == EFI_SUCCESS && !handles.is_null() && count > 0 {
            for i in 0..count {
                let h = *handles.add(i);
                if let Some(sfs) = get_sfs(bs, h) {
                    if let Some(r) = try_volume(con, sfs, h as u64) {
                        free_pool_fn(bs)(handles as *mut c_void);
                        break 'found r;
                    }
                }
            }
            free_pool_fn(bs)(handles as *mut c_void);
        }

        dbg(con, "NOT FOUND on any volume");
        return None;
    };

    // ── Allocate and read ─────────────────────────────────────────────────────
    dbg_hex(con, "file_size: ", file_size as u64);
    let pages = (file_size + 0xFFF) / 0x1000;
    let mut phys: EfiPhysAddr = 0;
    let st = ((*bs).allocate_pages)(0, 2, pages, &mut phys);
    dbg_hex(con, "allocate_pages status: ", st as u64);
    if st != EFI_SUCCESS {
        ((*file).close)(file);
        return None;
    }

    let buf = phys as *mut u8;
    let mut rsize = file_size;
    let st = ((*file).read)(file, &mut rsize, buf as *mut c_void);
    dbg_hex(con, "read status: ", st as u64);
    dbg_hex(con, "bytes read: ", rsize as u64);
    ((*file).close)(file);

    if st != EFI_SUCCESS || rsize == 0 {
        return None;
    }
    dbg(con, "=== SUCCESS ===");
    Some((buf, rsize))
}
