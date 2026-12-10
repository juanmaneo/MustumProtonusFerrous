//! Integration tests for `mpf_ntdll::heap`.

use mpf_ntdll::heap::{rtl_allocate_heap, rtl_free_heap, Heap};

#[test]
fn zero_size_allocate_heap_returns_a_freeable_pointer() {
    let heap = Heap::new();
    let pointer = rtl_allocate_heap(&heap, 0, false);

    assert!(
        !pointer.is_null(),
        "RtlAllocateHeap should allocate a minimal block for a zero-size request"
    );
    assert_eq!(
        rtl_free_heap(&heap, pointer),
        1_u8,
        "the zero-size allocation should be freeable"
    );
}

#[test]
fn free_heap_returns_boolean_for_null_and_invalid_pointers() {
    let heap = Heap::new();

    assert_eq!(
        rtl_free_heap(&heap, core::ptr::null_mut()),
        1_u8,
        "freeing NULL should succeed"
    );
    assert_eq!(
        rtl_free_heap(&heap, 0x1234 as *mut u8),
        0_u8,
        "an invalid pointer should fail"
    );
}
