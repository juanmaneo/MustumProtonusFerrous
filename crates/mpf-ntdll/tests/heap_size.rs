//! Public `RtlSizeHeap` contract checks derived from Wine 11.22's `heap.c`.
//!
//! Source: <https://github.com/wine-mirror/wine/blob/wine-11.22/dlls/ntdll/heap.c>
//! `RtlSizeHeap` initializes its result to `~(SIZE_T)0`, keeps that value when
//! `unsafe_block_from_ptr` rejects the block, and delegates accepted blocks to
//! `heap_size`. `heap_size` returns the large block's `data_size` or a block's
//! total size minus overhead; `heap_allocate_block` sets tail slack so this is
//! the originally requested size, including zero. Wine rejects misaligned
//! pointers before reading a block header. For other invalid pointers, Wine's
//! validation may inspect caller memory, so these tests exercise this Rust
//! implementation's exact-address lookup instead of reproducing that read.

use mpf_ntdll::heap::{rtl_allocate_heap, rtl_free_heap, rtl_size_heap, Heap};

#[test]
fn size_heap_returns_the_requested_size_of_a_live_allocation() {
    let heap = Heap::new();
    let pointer = rtl_allocate_heap(&heap, 37, false);
    assert!(!pointer.is_null());

    assert_eq!(rtl_size_heap(&heap, pointer), 37);
    assert_eq!(rtl_free_heap(&heap, pointer), 1);
}

#[test]
fn size_heap_reports_zero_for_a_zero_size_allocation() {
    let heap = Heap::new();
    let pointer = rtl_allocate_heap(&heap, 0, false);
    assert!(!pointer.is_null());

    assert_eq!(rtl_size_heap(&heap, pointer), 0);
    assert_eq!(rtl_free_heap(&heap, pointer), 1);
}

#[test]
fn size_heap_returns_size_t_max_for_null_unknown_and_foreign_pointers() {
    let heap = Heap::new();
    assert_eq!(rtl_size_heap(&heap, core::ptr::null()), usize::MAX);

    let unknown = core::ptr::NonNull::<u128>::dangling().as_ptr().cast::<u8>();
    assert_eq!(rtl_size_heap(&heap, unknown), usize::MAX);

    let other_heap = Heap::new();
    let foreign_pointer = rtl_allocate_heap(&other_heap, 23, false);
    assert!(!foreign_pointer.is_null());
    assert_eq!(rtl_size_heap(&heap, foreign_pointer), usize::MAX);
    assert_eq!(rtl_size_heap(&other_heap, foreign_pointer), 23);
    assert_eq!(rtl_free_heap(&other_heap, foreign_pointer), 1);
}

#[test]
fn size_heap_returns_size_t_max_for_a_freed_pointer() {
    let heap = Heap::new();
    let pointer = rtl_allocate_heap(&heap, 37, false);
    assert!(!pointer.is_null());

    assert_eq!(rtl_size_heap(&heap, pointer), 37);
    assert_eq!(rtl_free_heap(&heap, pointer), 1);
    assert_eq!(rtl_size_heap(&heap, pointer), usize::MAX);
}

#[test]
fn size_heap_returns_size_t_max_for_a_misaligned_pointer() {
    let heap = Heap::new();
    let pointer = rtl_allocate_heap(&heap, 8, false);
    assert!(!pointer.is_null());

    assert_eq!(rtl_size_heap(&heap, pointer.wrapping_add(1)), usize::MAX);
    assert_eq!(rtl_free_heap(&heap, pointer), 1);
}
