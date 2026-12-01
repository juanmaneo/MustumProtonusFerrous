use mpf_compobj_dll16::{MallocAllocator, MallocState};

#[test]
fn get_malloc_shares_the_process_allocator_and_adds_a_reference() {
    let mut state = MallocState::default();
    let first = state.get_malloc();
    let second = state.get_malloc();

    assert_eq!(
        first.allocator_id(),
        second.allocator_id(),
        "CoGetMalloc should return the shared allocator"
    );
    assert_eq!(
        first.reference_count(),
        3,
        "the shared allocator should retain its initial reference and both returned references"
    );
}

#[test]
fn releasing_last_reference_clears_the_shared_allocator() {
    let mut state = MallocState::default();
    let allocator = state.get_malloc();
    let allocator_id = allocator.allocator_id();

    assert_eq!(
        allocator.release(),
        1,
        "releasing the caller reference should leave the process-held reference"
    );
    assert_eq!(
        state.uninitialize(),
        0,
        "uninitialization should release the final process-held reference"
    );
    let replacement = state.get_malloc();

    assert_ne!(
        replacement.allocator_id(),
        allocator_id,
        "the next CoGetMalloc should construct a new allocator after destruction"
    );
    assert_eq!(
        replacement.reference_count(),
        2,
        "the replacement should carry its constructor and caller references"
    );
}

#[test]
fn standard_malloc_instances_are_independent() {
    let first = MallocAllocator::create_standard();
    let second = MallocAllocator::create_standard();

    assert_ne!(
        first.allocator_id(),
        second.allocator_id(),
        "CoCreateStandardMalloc should construct an independent allocator"
    );
    assert_eq!(
        first.reference_count(),
        1,
        "a new standard allocator should have one initial reference"
    );
    assert_eq!(
        second.reference_count(),
        1,
        "a second standard allocator should have one initial reference"
    );
}

#[test]
fn allocations_support_size_and_reallocation_semantics() {
    let allocator = MallocAllocator::create_standard();
    let allocation = allocator
        .alloc(8)
        .expect("an 8-byte allocation should succeed");

    assert_eq!(
        allocator.get_size(&allocation),
        Some(8),
        "GetSize should report the requested allocation size"
    );
    assert_eq!(
        allocator.did_alloc(&allocation),
        -1,
        "Wine's DidAlloc implementation always reports that it cannot determine ownership"
    );

    let resized = allocator
        .realloc(Some(allocation), 16)
        .expect("a nonzero reallocation should succeed");
    assert_eq!(
        allocator.get_size(&resized),
        Some(16),
        "Realloc should update the reported allocation size"
    );

    assert!(
        allocator.realloc(Some(resized), 0).is_none(),
        "Realloc to zero should free and return no allocation"
    );
    assert_eq!(
        allocator.did_alloc(&resized),
        -1,
        "Wine's DidAlloc result does not change after the allocation is freed"
    );
}

#[test]
fn allocator_free_and_heap_minimize_match_wine_contract() {
    let allocator = MallocAllocator::create_standard();
    let allocation = allocator
        .alloc(4)
        .expect("a 4-byte allocation should succeed");

    assert!(
        allocator.free(allocation),
        "Free should report that an owned allocation was released"
    );
    assert!(
        !allocator.free(allocation),
        "Free should not release the same allocation twice"
    );
    assert!(
        allocator.heap_minimize().is_none(),
        "Wine's HeapMinimize implementation returns null"
    );
}
