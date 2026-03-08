// kernel/src/gop.rs — UEFI GOP framebuffer setup.
// Finds the best available mode and returns framebuffer info.

use crate::uefi::{
    BootServices, EfiHandle, EfiStatus, GopModeInfo, GopPixelFormat, GraphicsOutput, Guid,
    EFI_SUCCESS, GOP_GUID, OPEN_PROTOCOL_GET_PROTOCOL,
};
use core::ffi::c_void;

pub struct Framebuffer {
    pub base: u64, // physical base address
    pub width: u32,
    pub height: u32,
    pub pixels_per_scanline: u32,
    pub format: PixelFormat,
}

#[derive(Copy, Clone, PartialEq)]
pub enum PixelFormat {
    Bgr,
    Rgb,
    Unknown,
}

/// Open the GOP protocol and set the best (widest) mode.
/// Returns framebuffer info on success.
pub unsafe fn init(bs: *mut BootServices, image_handle: EfiHandle) -> Option<Framebuffer> {
    // Locate GOP
    let mut gop_ptr: *mut c_void = core::ptr::null_mut();
    let st = ((*bs).locate_protocol)(
        &GOP_GUID as *const Guid,
        core::ptr::null_mut(),
        &mut gop_ptr,
    );
    if st != EFI_SUCCESS || gop_ptr.is_null() {
        return None;
    }

    let gop = gop_ptr as *mut GraphicsOutput;

    // Enumerate modes and pick the widest 32bpp mode
    let max_mode = (*(*gop).mode).max_mode;
    let mut best_mode: u32 = (*(*gop).mode).mode; // current as fallback
    let mut best_w: u32 = 0;
    let mut best_h: u32 = 0;

    for m in 0..max_mode {
        let mut info_size: usize = 0;
        let mut info_ptr: *const GopModeInfo = core::ptr::null();
        let st = ((*gop).query_mode)(gop, m, &mut info_size, &mut info_ptr);
        if st != EFI_SUCCESS || info_ptr.is_null() {
            continue;
        }

        let info = &*info_ptr;
        // Skip non-pixel formats
        if info.pixel_format == GopPixelFormat::BltOnly {
            continue;
        }

        let w = info.h_resolution;
        let h = info.v_resolution;

        // Target 1920x1080 exactly; fallback to closest fit under 1920x1080
        if w <= 1920 && h <= 1080 && w >= best_w {
            best_w = w;
            best_h = h;
            best_mode = m;
        }
    }

    // If current mode is already reasonable, keep it to avoid mode-set flicker
    {
        let cur = (*(*gop).mode).mode;
        let info = &*(*(*gop).mode).info;
        if info.h_resolution >= 800 && best_mode != cur {
            ((*gop).set_mode)(gop, best_mode);
        }
    }

    // Re-read mode info after potential mode set
    let info = &*(*(*gop).mode).info;
    let base = (*(*gop).mode).frame_buffer_base;
    let format = match info.pixel_format {
        GopPixelFormat::BgrReserved8Bit => PixelFormat::Bgr,
        GopPixelFormat::RgbReserved8Bit => PixelFormat::Rgb,
        _ => PixelFormat::Bgr, // assume BGR
    };

    let _ = image_handle; // not needed for locate_protocol path

    Some(Framebuffer {
        base,
        width: info.h_resolution,
        height: info.v_resolution,
        pixels_per_scanline: info.pixels_per_scan_line,
        format,
    })
}
