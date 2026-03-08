// user/src/allocator.rs
use core::alloc::{GlobalAlloc, Layout};
use core::ptr;

// 64 MiB heap
const HEAP_SIZE: usize = 12 * 1024 * 1024;

// Each block starts with a 16-byte header aligned to 16 bytes.
// Bit 0 of `size_flags` is the free flag; bits 1..63 are the total block size
// (header + payload + any tail padding to 16-byte boundary).
// `prev_size` is the total size of the immediately preceding block (0 for
// the first block), enabling backward coalescing in O(1).

const HDR: usize = 16; // sizeof Header must equal HDR

#[repr(C)]
struct Header {
    size_flags: usize, // total block size | free_bit
    prev_size: usize,  // total size of previous block (0 = no prev)
}

impl Header {
    #[inline]
    fn is_free(&self) -> bool {
        self.size_flags & 1 == 1
    }
    #[inline]
    fn total(&self) -> usize {
        self.size_flags & !1
    }
    #[inline]
    fn set_free(&mut self, f: bool) {
        if f {
            self.size_flags |= 1;
        } else {
            self.size_flags &= !1;
        }
    }
    #[inline]
    fn set_total(&mut self, s: usize) {
        self.size_flags = (s & !1) | (self.size_flags & 1);
    }
}

// Align HEAP to 16 bytes so that `Header` and the data following it are
// both 16-byte aligned.
#[repr(C, align(16))]
struct HeapBacking([u8; HEAP_SIZE]);

static mut HEAP: HeapBacking = HeapBacking([0u8; HEAP_SIZE]);
static mut READY: bool = false;

#[inline]
unsafe fn heap_base() -> *mut Header {
    HEAP.0.as_mut_ptr() as *mut Header
}

#[inline]
unsafe fn heap_end() -> *mut Header {
    (heap_base() as usize + HEAP_SIZE) as *mut Header
}

unsafe fn ensure_init() {
    if READY {
        return;
    }
    let h = heap_base();
    (*h).size_flags = (HEAP_SIZE & !1) | 1; // full heap, free
    (*h).prev_size = 0;
    READY = true;
}

pub struct Allocator;

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ensure_init();
        // We always return data at block+HDR. For align ≤ 16 this is fine
        // since HDR=16 and the heap base is 16-aligned.  For larger alignments
        // we over-allocate by (align - 16) extra bytes and align the returned
        // pointer, storing the real header offset just before the pointer.
        let align = layout.align();
        let payload = layout.size();

        let mut cur = heap_base();
        while cur < heap_end() {
            let total = (*cur).total();
            if total == 0 {
                break;
            }

            if (*cur).is_free() {
                let data_start = cur as usize + HDR;
                let aligned_start = (data_start + align - 1) & !(align - 1);
                let overhead = aligned_start - (cur as usize); // hdr + any pad
                                                               // We need to fit overhead + payload inside `total`, rounded to 16.
                let needed = (overhead + payload + 15) & !15;
                let needed = needed.max(HDR + 16); // block can't be smaller than HDR+16

                if total >= needed {
                    let leftover = total - needed;
                    if leftover >= HDR + 16 {
                        // Split: carve off a new free block at the tail.
                        let next_ptr = (cur as usize + needed) as *mut Header;
                        (*next_ptr).size_flags = (leftover & !1) | 1;
                        (*next_ptr).prev_size = needed;

                        let after = (next_ptr as usize + leftover) as *mut Header;
                        if after < heap_end() {
                            (*after).prev_size = leftover;
                        }

                        (*cur).set_total(needed);
                    }
                    (*cur).set_free(false);

                    if align <= HDR {
                        // Common path: return data right after header.
                        return (cur as usize + HDR) as *mut u8;
                    }
                    // Alignment > 16: store the header pointer offset just before
                    // the aligned return address so dealloc can find the header.
                    let ret = aligned_start as *mut u8;
                    let slot = (aligned_start - core::mem::size_of::<usize>()) as *mut usize;
                    *slot = aligned_start - cur as usize; // offset from header base
                    return ret;
                }
            }

            cur = (cur as usize + total) as *mut Header;
        }

        ptr::null_mut()
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr.is_null() {
            return;
        }

        let hdr = if layout.align() <= HDR {
            (ptr as usize - HDR) as *mut Header
        } else {
            let slot = (ptr as usize - core::mem::size_of::<usize>()) as *const usize;
            (ptr as usize - *slot) as *mut Header
        };

        (*hdr).set_free(true);

        // Forward coalesce with next block.
        let my_total = (*hdr).total();
        let next = (hdr as usize + my_total) as *mut Header;
        if next < heap_end() && (*next).is_free() {
            let nt = (*next).total();
            let merged = my_total + nt;
            (*hdr).set_total(merged);
            let after = (hdr as usize + merged) as *mut Header;
            if after < heap_end() {
                (*after).prev_size = merged;
            }
        }

        // Backward coalesce with previous block.
        if (*hdr).prev_size > 0 {
            let prev = (hdr as usize - (*hdr).prev_size) as *mut Header;
            if (*prev).is_free() {
                let merged = (*prev).total() + (*hdr).total();
                (*prev).set_total(merged);
                let after = (prev as usize + merged) as *mut Header;
                if after < heap_end() {
                    (*after).prev_size = merged;
                }
            }
        }
    }
}

#[global_allocator]
pub static GLOBAL: Allocator = Allocator;

#[alloc_error_handler]
fn on_oom(_layout: Layout) -> ! {
    loop {}
}
