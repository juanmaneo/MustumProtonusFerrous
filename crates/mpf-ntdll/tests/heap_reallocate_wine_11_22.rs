//! `RtlReAllocateHeap` behavior checks derived from Wine 11.22's `heap.c`.
//!
//! Source: <https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/ntdll/heap.c>
//! In `RtlReAllocateHeap`, a null pointer fails; a failed resize/allocation
//! leaves the original block intact; successful fallback copies
//! `min(size, old_size)` bytes and frees the old block. `HEAP_ZERO_MEMORY`
//! initializes the newly exposed bytes.

use mpf_ntdll::heap::{rtl_allocate_heap, rtl_free_heap, rtl_reallocate_heap, rtl_size_heap, Heap};

#[test]
fn reallocating_to_a_larger_block_preserves_bytes_and_zeroes_the_extension() {
    let heap = Heap::new();
    let original = rtl_allocate_heap(&heap, 8, false);
    assert!(!original.is_null());
    unsafe { original.write_bytes(0x5a, 8) };

    let resized = rtl_reallocate_heap(&heap, original, 24, true);
    assert!(!resized.is_null());
    assert_ne!(
        resized, original,
        "growing beyond the original layout moves it"
    );
    let contents = unsafe { std::slice::from_raw_parts(resized, 24) };
    assert_eq!(&contents[..8], &[0x5a; 8]);
    assert!(contents[8..].iter().all(|&byte| byte == 0));
    assert_eq!(rtl_size_heap(&heap, resized), 24);
    assert_eq!(rtl_size_heap(&heap, original), usize::MAX);
    assert_eq!(rtl_free_heap(&heap, resized), 1);
}

#[test]
fn reallocating_within_the_original_layout_keeps_the_pointer_and_contents() {
    let heap = Heap::new();
    let original = rtl_allocate_heap(&heap, 32, false);
    assert!(!original.is_null());
    unsafe { original.write_bytes(0xa5, 32) };

    let shrunk = rtl_reallocate_heap(&heap, original, 12, false);
    assert_eq!(shrunk, original);
    assert_eq!(rtl_size_heap(&heap, shrunk), 12);
    assert!(unsafe { std::slice::from_raw_parts(shrunk, 12) }
        .iter()
        .all(|&byte| byte == 0xa5));

    let regrown = rtl_reallocate_heap(&heap, shrunk, 24, true);
    assert_eq!(regrown, original);
    let contents = unsafe { std::slice::from_raw_parts(regrown, 24) };
    assert_eq!(&contents[..12], &[0xa5; 12]);
    assert!(contents[12..].iter().all(|&byte| byte == 0));
    assert_eq!(rtl_free_heap(&heap, regrown), 1);
}

#[test]
fn reallocating_null_unknown_or_impossible_requests_fails_safely() {
    let heap = Heap::new();
    assert!(rtl_reallocate_heap(&heap, core::ptr::null_mut(), 16, false).is_null());
    assert!(rtl_reallocate_heap(&heap, core::ptr::null_mut(), 0, false).is_null());

    let one_byte = rtl_allocate_heap(&heap, 1, false);
    assert!(!one_byte.is_null());
    let zero_size = rtl_reallocate_heap(&heap, one_byte, 0, false);
    assert_eq!(zero_size, one_byte);
    assert_eq!(rtl_size_heap(&heap, zero_size), 0);
    assert_eq!(rtl_free_heap(&heap, zero_size), 1);

    let unknown = core::ptr::NonNull::<u8>::dangling().as_ptr();
    assert!(rtl_reallocate_heap(&heap, unknown, 16, false).is_null());

    let original = rtl_allocate_heap(&heap, 16, false);
    assert!(!original.is_null());
    unsafe { original.write_bytes(0x3c, 16) };

    assert!(rtl_reallocate_heap(&heap, original, usize::MAX, true).is_null());
    assert_eq!(rtl_size_heap(&heap, original), 16);
    assert!(unsafe { std::slice::from_raw_parts(original, 16) }
        .iter()
        .all(|&byte| byte == 0x3c));
    assert_eq!(rtl_free_heap(&heap, original), 1);
}
