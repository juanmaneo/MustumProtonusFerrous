//! Process heap: `RtlAllocateHeap` / `RtlFreeHeap` / `RtlSizeHeap` equivalents.
//!
//! Mirrors `dlls/ntdll/heap.c` in reference Wine at the API level. The
//! backing store is Rust's global allocator; block layouts are tracked so
//! `RtlFreeHeap` can validate and deallocate safely.

use std::alloc::{alloc, dealloc, Layout};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const HEAP_ALIGN: usize = 16;

struct Block {
    layout: Layout,
    requested_size: usize,
}

pub struct Heap {
    blocks: Mutex<HashMap<usize, Block>>,
}

impl Heap {
    pub fn new() -> Self {
        Heap {
            blocks: Mutex::new(HashMap::new()),
        }
    }

    /// Allocates `size` bytes; a zero-size request still returns a freeable
    /// minimal block, matching `RtlAllocateHeap`. Returns null on allocation
    /// failure or when the requested size cannot form a valid layout.
    pub fn allocate(&self, size: usize, zero_memory: bool) -> *mut u8 {
        let allocation_size = size.max(1);
        let Ok(layout) = Layout::from_size_align(allocation_size, HEAP_ALIGN) else {
            return core::ptr::null_mut();
        };
        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            return core::ptr::null_mut();
        }
        if zero_memory {
            unsafe { ptr.write_bytes(0, size) };
        }
        self.blocks.lock().unwrap().insert(
            ptr as usize,
            Block {
                layout,
                requested_size: size,
            },
        );
        ptr
    }

    /// Frees a block previously returned by `allocate`. Returns false (and
    /// does not deallocate) for unknown pointers.
    pub fn free(&self, ptr: *mut u8) -> bool {
        if ptr.is_null() {
            return false;
        }
        let block = self.blocks.lock().unwrap().remove_entry(&(ptr as usize));
        match block {
            // Free exactly the block registered by `allocate`, never an
            // arbitrary caller-supplied pointer.
            Some((addr, block)) => {
                unsafe { dealloc(addr as *mut u8, block.layout) };
                true
            }
            None => false,
        }
    }

    pub fn size_of(&self, ptr: *const u8) -> Option<usize> {
        self.blocks
            .lock()
            .unwrap()
            .get(&(ptr as usize))
            .map(|block| block.requested_size)
    }
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

/// The process heap, like `RtlProcessHeap()` in ntdll.
pub fn rtl_process_heap() -> &'static Heap {
    static HEAP: OnceLock<Heap> = OnceLock::new();
    HEAP.get_or_init(Heap::new)
}

pub fn rtl_allocate_heap(heap: &Heap, size: usize, zero_memory: bool) -> *mut u8 {
    heap.allocate(size, zero_memory)
}

/// Returns the requested size of a live allocation, or `usize::MAX` for an
/// invalid or unknown pointer, matching `RtlSizeHeap`'s `~(SIZE_T)0` failure
/// value. The lookup uses the allocation registry and never dereferences `ptr`.
#[must_use]
pub fn rtl_size_heap(heap: &Heap, ptr: *const u8) -> usize {
    heap.size_of(ptr).unwrap_or(usize::MAX)
}

/// Returns the 8-bit `BOOLEAN` result used by `RtlFreeHeap`: `1` on success
/// (including for a null pointer) and `0` for an invalid or unknown pointer.
pub fn rtl_free_heap(heap: &Heap, ptr: *mut u8) -> u8 {
    u8::from(ptr.is_null() || heap.free(ptr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_zeroes_on_request() {
        let heap = Heap::new();
        let p = heap.allocate(64, true);
        assert!(!p.is_null());
        let bytes = unsafe { std::slice::from_raw_parts(p, 64) };
        assert!(bytes.iter().all(|&b| b == 0));
        assert_eq!(heap.size_of(p), Some(64));
        assert!(heap.free(p));
    }

    #[test]
    fn allocate_without_zero_keeps_contents_writable() {
        let heap = Heap::new();
        let p = heap.allocate(8, false);
        unsafe { p.write_bytes(0xAA, 8) };
        assert_eq!(unsafe { *p }, 0xAA);
        assert!(heap.free(p));
    }

    #[test]
    fn impossible_sizes_return_null_instead_of_panicking() {
        let heap = Heap::new();
        // Rejected by Layout: rounded up to the alignment it exceeds isize::MAX.
        assert!(heap.allocate(usize::MAX, false).is_null());
        // A valid layout that no allocator can satisfy.
        let largest_layout = isize::MAX as usize - (HEAP_ALIGN - 1);
        assert!(heap.allocate(largest_layout, true).is_null());
    }

    #[test]
    fn default_heap_is_empty() {
        let heap = Heap::default();
        assert_eq!(heap.size_of(0x1000 as *const u8), None);
    }

    #[test]
    fn zero_size_and_unknown_pointers() {
        let heap = Heap::new();
        let zero_size = heap.allocate(0, false);
        assert!(!zero_size.is_null());
        assert!(heap.free(zero_size));
        assert!(!heap.free(0x1234 as *mut u8));
        assert!(!heap.free(core::ptr::null_mut()));
    }

    #[test]
    fn rtl_wrappers_and_process_heap() {
        let heap = rtl_process_heap();
        let p = rtl_allocate_heap(heap, 32, true);
        assert!(!p.is_null());
        assert_eq!(rtl_free_heap(heap, p), 1_u8);
        assert_eq!(rtl_free_heap(heap, 0x1234 as *mut u8), 0_u8);
        assert_eq!(rtl_free_heap(heap, core::ptr::null_mut()), 1_u8);
        assert!(std::ptr::eq(rtl_process_heap(), heap));
    }
}
