//! Public-API behaviour of `ThunkAllocator` for the `#else` (unsupported
//! architecture) branch and `DllMain`'s reserved-argument check in
//! `dlls/atlthunk/atlthunk.c`, plus the error messages of [`AtlThunkError`].

use mpf_atlthunk::{AtlThunkError, ThunkAllocator};

#[test]
fn unsupported_architecture_allocates_nothing() {
    // Mirrors the `#else` branch: AtlThunk_AllocateData returns NULL and no page is created.
    let mut allocator = ThunkAllocator::unsupported_architecture();

    assert_eq!(
        allocator.allocate().err(),
        Some(AtlThunkError::UnsupportedArchitecture)
    );
    assert_eq!(allocator.pool_count(), 0);
    assert!(!allocator.process_detach(false));
}

#[test]
fn process_detach_with_reserved_argument_keeps_the_idle_pool() {
    // Mirrors DllMain: `if (reserved) break;` skips the current_pool release.
    let mut allocator = ThunkAllocator::new(13).expect("valid code size");
    let handle = allocator.allocate().expect("allocation succeeds");
    assert_eq!(allocator.free(&handle), Ok(false));
    assert_eq!(allocator.pool_count(), 1);

    assert!(!allocator.process_detach(true));
    assert_eq!(allocator.pool_count(), 1);

    assert!(allocator.process_detach(false));
    assert_eq!(allocator.pool_count(), 0);
}

#[test]
fn error_messages_describe_each_failure() {
    assert_eq!(
        AtlThunkError::InvalidCodeSize(0).to_string(),
        "thunk code size 0 is zero or larger than one 4096-byte page"
    );
    assert_eq!(
        AtlThunkError::InvalidCodeSize(4097).to_string(),
        "thunk code size 4097 is zero or larger than one 4096-byte page"
    );
    assert_eq!(
        AtlThunkError::InvalidHandle.to_string(),
        "thunk handle is not active in this allocator"
    );
    assert_eq!(
        AtlThunkError::PoolExhausted.to_string(),
        "thunk pool has no free slot"
    );
    assert_eq!(
        AtlThunkError::UnsupportedArchitecture.to_string(),
        "thunk allocation is not supported on this architecture"
    );
}
