mod common;

use common::{FakeHeap, ERROR_NOT_ENOUGH_MEMORY};
use mpf_netutils::{netapip_buffer_allocate, ERROR_INVALID_PARAMETER, NERR_SUCCESS};

#[test]
fn alias_allocates_the_requested_size() {
    let mut heap = FakeHeap::default();
    let mut buffer = None;
    assert_eq!(
        netapip_buffer_allocate(&mut heap, 24, Some(&mut buffer)),
        NERR_SUCCESS,
        "alias allocation should succeed"
    );
    assert_eq!(buffer, Some(1), "alias should return the allocated block");
    assert_eq!(
        heap.live,
        [(1, 24)],
        "alias should pass the size to the heap"
    );
}

#[test]
fn alias_propagates_the_heap_error_and_clears_the_output() {
    let mut heap = FakeHeap::default();
    heap.fail_alloc = true;
    let mut buffer = Some(7);
    assert_eq!(
        netapip_buffer_allocate(&mut heap, 24, Some(&mut buffer)),
        ERROR_NOT_ENOUGH_MEMORY,
        "alias should return the heap error"
    );
    assert_eq!(
        buffer, None,
        "failed alias allocation should clear the output"
    );
}

#[test]
fn alias_rejects_null_output_without_calling_the_heap() {
    let mut heap = FakeHeap::default();
    assert_eq!(
        netapip_buffer_allocate(&mut heap, 24, None),
        ERROR_INVALID_PARAMETER,
        "alias should reject a null output"
    );
    assert!(heap.live.is_empty(), "null output should not call the heap");
}
