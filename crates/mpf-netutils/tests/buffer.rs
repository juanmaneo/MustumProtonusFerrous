mod common;

use common::{FakeHeap, ERROR_NOT_ENOUGH_MEMORY};
use mpf_netutils::{
    net_api_buffer_allocate, net_api_buffer_free, net_api_buffer_reallocate, net_api_buffer_size,
    ERROR_INVALID_PARAMETER, NERR_SUCCESS,
};

#[test]
fn allocate_returns_a_block_of_the_requested_size() {
    let mut heap = FakeHeap::default();
    let mut buffer = None;
    assert_eq!(
        net_api_buffer_allocate(&mut heap, 16, Some(&mut buffer)),
        NERR_SUCCESS,
        "allocate should succeed"
    );
    assert_eq!(buffer, Some(1), "allocate should store the block");
    assert_eq!(heap.live, [(1, 16)], "allocate should request 16 bytes");
}

#[test]
fn allocate_null_out_pointer_is_invalid_parameter_and_skips_the_heap() {
    let mut heap = FakeHeap::default();
    assert_eq!(
        net_api_buffer_allocate(&mut heap, 16, None),
        ERROR_INVALID_PARAMETER,
        "a NULL out-pointer should be ERROR_INVALID_PARAMETER"
    );
    assert!(
        heap.live.is_empty(),
        "a NULL out-pointer should not allocate"
    );
}

#[test]
fn allocate_failure_returns_the_heap_error_and_clears_the_output() {
    let mut heap = FakeHeap::default();
    heap.fail_alloc = true;
    let mut buffer = Some(7);
    assert_eq!(
        net_api_buffer_allocate(&mut heap, 16, Some(&mut buffer)),
        ERROR_NOT_ENOUGH_MEMORY,
        "a failed allocation should return the heap error"
    );
    assert_eq!(buffer, None, "a failed allocation should store NULL");
}

#[test]
fn reallocate_nonzero_resizes_the_live_block() {
    let mut heap = FakeHeap::default();
    let mut first = None;
    net_api_buffer_allocate(&mut heap, 16, Some(&mut first));
    let mut new = None;
    assert_eq!(
        net_api_buffer_reallocate(&mut heap, first, 32, &mut new),
        NERR_SUCCESS,
        "reallocate should succeed"
    );
    assert_eq!(new, first, "reallocate should keep the handle");
    assert_eq!(heap.live, [(1, 32)], "reallocate should resize the block");
}

#[test]
fn reallocate_without_an_old_block_allocates() {
    let mut heap = FakeHeap::default();
    let mut new = None;
    assert_eq!(
        net_api_buffer_reallocate(&mut heap, None, 8, &mut new),
        NERR_SUCCESS,
        "reallocate from NULL should succeed"
    );
    assert_eq!(
        new,
        Some(1),
        "reallocate from NULL should store the new block"
    );
    assert_eq!(
        heap.live,
        [(1, 8)],
        "reallocate from NULL should allocate 8 bytes"
    );
}

#[test]
fn reallocate_failure_stores_null_and_keeps_the_old_block() {
    let mut heap = FakeHeap::default();
    let mut old = None;
    net_api_buffer_allocate(&mut heap, 16, Some(&mut old));
    heap.fail_alloc = true;
    let mut new = Some(9);
    assert_eq!(
        net_api_buffer_reallocate(&mut heap, old, 32, &mut new),
        ERROR_NOT_ENOUGH_MEMORY,
        "a failed resize should return the heap error"
    );
    assert_eq!(new, None, "a failed resize should store NULL");
    assert_eq!(
        heap.live,
        [(1, 16)],
        "a failed resize should keep the old block"
    );
}

#[test]
fn reallocate_zero_frees_the_block_and_clears_the_output() {
    let mut heap = FakeHeap::default();
    let mut old = None;
    net_api_buffer_allocate(&mut heap, 16, Some(&mut old));
    let mut new = Some(9);
    assert_eq!(
        net_api_buffer_reallocate(&mut heap, old, 0, &mut new),
        NERR_SUCCESS,
        "a zero-size reallocate should succeed"
    );
    assert_eq!(new, None, "a zero-size reallocate should store NULL");
    assert!(
        heap.live.is_empty(),
        "a zero-size reallocate should free the block"
    );
}

#[test]
fn reallocate_zero_free_failure_keeps_the_output() {
    let mut heap = FakeHeap::default();
    let mut new = Some(9);
    assert_eq!(
        net_api_buffer_reallocate(&mut heap, Some(99), 0, &mut new),
        ERROR_INVALID_PARAMETER,
        "freeing an unknown block should return the heap error"
    );
    assert_eq!(
        new,
        Some(9),
        "a failed free should leave the output untouched"
    );
}

#[test]
fn free_returns_success_for_live_unknown_and_null_blocks() {
    let mut heap = FakeHeap::default();
    let mut buffer = None;
    net_api_buffer_allocate(&mut heap, 16, Some(&mut buffer));
    assert_eq!(
        net_api_buffer_free(&mut heap, buffer),
        NERR_SUCCESS,
        "freeing a live block"
    );
    assert!(heap.live.is_empty(), "freeing should release the block");
    assert_eq!(
        net_api_buffer_free(&mut heap, Some(99)),
        NERR_SUCCESS,
        "freeing an unknown block"
    );
    assert_eq!(
        net_api_buffer_free(&mut heap, None),
        NERR_SUCCESS,
        "freeing NULL"
    );
}

#[test]
fn size_reports_the_block_size() {
    let mut heap = FakeHeap::default();
    let mut buffer = None;
    net_api_buffer_allocate(&mut heap, 32, Some(&mut buffer));
    let mut bytes = 0;
    assert_eq!(
        net_api_buffer_size(&mut heap, buffer, &mut bytes),
        NERR_SUCCESS,
        "size should succeed"
    );
    assert_eq!(bytes, 32, "size should report the allocated size");
}

#[test]
fn size_null_block_is_invalid_parameter_and_leaves_the_output() {
    let mut heap = FakeHeap::default();
    let mut bytes = 0xffff_fffe;
    assert_eq!(
        net_api_buffer_size(&mut heap, None, &mut bytes),
        ERROR_INVALID_PARAMETER,
        "a NULL block should be ERROR_INVALID_PARAMETER"
    );
    assert_eq!(
        bytes, 0xffff_fffe,
        "a NULL block should leave the output untouched"
    );
}

#[test]
fn size_of_an_unknown_block_reports_zero() {
    let mut heap = FakeHeap::default();
    let mut bytes = 7;
    assert_eq!(
        net_api_buffer_size(&mut heap, Some(99), &mut bytes),
        NERR_SUCCESS,
        "size of an unknown block should still succeed"
    );
    assert_eq!(bytes, 0, "a failed HeapSize should report 0");
}
