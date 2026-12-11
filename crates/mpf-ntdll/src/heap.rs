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
        let mut blocks = match self.blocks.lock() {
            Ok(blocks) => blocks,
            Err(_) => return core::ptr::null_mut(),
        };
        if blocks.try_reserve(1).is_err() {
            return core::ptr::null_mut();
        }
        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            return core::ptr::null_mut();
        }
        if zero_memory {
            unsafe { ptr.write_bytes(0, size) };
        }
        blocks.insert(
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
        let block = match self.blocks.lock() {
            Ok(mut blocks) => blocks.remove_entry(&(ptr as usize)),
            Err(_) => return false,
        };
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
        match self.blocks.lock() {
            Ok(blocks) => blocks
                .get(&(ptr as usize))
                .map(|block| block.requested_size),
            Err(_) => None,
        }
    }

    /// Resizes a live allocation, preserving its contents up to the smaller of
    /// its old and new sizes. Newly exposed bytes are zeroed when requested.
    /// Returns null for null or unknown pointers, invalid sizes, and allocation
    /// failure; on failure the original allocation remains live and unchanged.
    pub fn reallocate(&self, ptr: *mut u8, size: usize, zero_memory: bool) -> *mut u8 {
        self.reallocate_inner(ptr, size, zero_memory)
    }

    fn reallocate_inner(&self, ptr: *mut u8, size: usize, zero_memory: bool) -> *mut u8 {
        if ptr.is_null() {
            return core::ptr::null_mut();
        }

        let Ok(new_layout) = Layout::from_size_align(size.max(1), HEAP_ALIGN) else {
            return core::ptr::null_mut();
        };
        let mut blocks = match self.blocks.lock() {
            Ok(blocks) => blocks,
            Err(_) => return core::ptr::null_mut(),
        };
        let old_address = ptr as usize;
        let Some(old_block) = blocks.get(&old_address) else {
            return core::ptr::null_mut();
        };
        let old_size = old_block.requested_size;
        let old_layout = old_block.layout;

        if new_layout.size() <= old_layout.size() {
            if zero_memory && size > old_size {
                unsafe { ptr.add(old_size).write_bytes(0, size - old_size) };
            }
            if let Some(block) = blocks.get_mut(&old_address) {
                block.requested_size = size;
                return ptr;
            }
            return core::ptr::null_mut();
        }

        if blocks.try_reserve(1).is_err() {
            return core::ptr::null_mut();
        }
        let new_ptr = unsafe { alloc(new_layout) };
        if new_ptr.is_null() {
            return core::ptr::null_mut();
        }
        let new_address = new_ptr as usize;
        if blocks.contains_key(&new_address) {
            unsafe { dealloc(new_ptr, new_layout) };
            return core::ptr::null_mut();
        }

        unsafe {
            core::ptr::copy_nonoverlapping(ptr, new_ptr, old_size.min(size));
            if zero_memory && size > old_size {
                new_ptr.add(old_size).write_bytes(0, size - old_size);
            }
        }

        let Some(removed_block) = blocks.remove(&old_address) else {
            unsafe { dealloc(new_ptr, new_layout) };
            return core::ptr::null_mut();
        };
        let replaced_block = blocks.insert(
            new_address,
            Block {
                layout: new_layout,
                requested_size: size,
            },
        );
        if let Some(replaced_block) = replaced_block {
            blocks.insert(new_address, replaced_block);
            blocks.insert(old_address, removed_block);
            unsafe { dealloc(new_ptr, new_layout) };
            return core::ptr::null_mut();
        }

        unsafe { dealloc(ptr, removed_block.layout) };
        new_ptr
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

pub fn rtl_reallocate_heap(heap: &Heap, ptr: *mut u8, size: usize, zero_memory: bool) -> *mut u8 {
    heap.reallocate(ptr, size, zero_memory)
}

/// Returns the requested size of a live allocation, or `usize::MAX` for an
/// invalid or unknown pointer, matching `RtlSizeHeap`'s `~(SIZE_T)0` failure
/// value. The lookup uses the allocation registry and never dereferences `ptr`.
#[must_use]
pub fn rtl_size_heap(heap: &Heap, ptr: *const u8) -> usize {
    match heap.size_of(ptr) {
        Some(size) => size,
        None => usize::MAX,
    }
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
