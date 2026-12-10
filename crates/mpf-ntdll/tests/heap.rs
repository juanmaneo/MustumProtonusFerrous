//! Integration tests for `mpf_ntdll::heap`.

use mpf_ntdll::heap::{rtl_allocate_heap, rtl_free_heap, Heap};
use mpf_ntdll::ntstatus::STATUS_SUCCESS;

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
        STATUS_SUCCESS,
        "the zero-size allocation should be freeable"
    );
}
