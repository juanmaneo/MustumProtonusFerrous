//! Behaviour of the global `current_pool` allocator in Wine's `atlthunk.c`,
//! checked through the public [`ThunkAllocator`] API.
//!
//! `test_thunk_proc` is ported from `dlls/atlthunk/tests/atlthunk.c`: it
//! allocates 513 thunks, which spans two pools for the x86-64 encoding.
//! The other expectations come from reading `AtlThunk_AllocateData`,
//! `AtlThunk_FreeData` and `DllMain` in `dlls/atlthunk/atlthunk.c`.

use super::*;

const X86_64_CODE_SIZE: usize = 13;
const X86_64_POOL_SIZE: usize = 315;
const TEST_PROC: u64 = 0x4000_1000;

#[test]
fn new_rejects_zero_and_oversized_encodings() {
    assert_eq!(
        ThunkAllocator::new(0).err(),
        Some(AtlThunkError::InvalidCodeSize(0))
    );
    assert_eq!(
        ThunkAllocator::new(4097).err(),
        Some(AtlThunkError::InvalidCodeSize(4097))
    );
    assert!(ThunkAllocator::new(X86_64_CODE_SIZE).is_ok());
}

#[test]
fn errors_implement_std_error() {
    fn assert_error<E: std::error::Error + Send + Sync + 'static>() {}
    assert_error::<AtlThunkError>();
}

#[test]
fn no_pool_is_created_until_the_first_allocation() {
    let mut allocator = ThunkAllocator::new(X86_64_CODE_SIZE).unwrap();
    assert_eq!(allocator.pool_count(), 0);

    allocator.allocate().unwrap();
    assert_eq!(allocator.pool_count(), 1);
}

#[test]
fn each_encoding_fills_its_pool_before_opening_the_next() {
    for (code_size, capacity) in [(13usize, 315usize), (15, 273), (16, 256)] {
        let mut allocator = ThunkAllocator::new(code_size).unwrap();
        let first: Vec<_> = (0..capacity)
            .map(|_| allocator.allocate().unwrap())
            .collect();
        assert_eq!(allocator.pool_count(), 1);

        let next = allocator.allocate().unwrap();
        assert_eq!(allocator.pool_count(), 2);
        assert_eq!(allocator.data_to_code(&next), Ok(0));
        assert_eq!(
            allocator.data_to_code(first.last().unwrap()),
            Ok((capacity - 1) * code_size)
        );
    }
}

#[test]
fn wine_thunk_proc_test_spans_two_pools() {
    // Mirrors test_thunk_proc() in dlls/atlthunk/tests/atlthunk.c (513 thunks).
    let mut allocator = ThunkAllocator::new(X86_64_CODE_SIZE).unwrap();
    let mut handles = Vec::new();
    for i in 0..513u64 {
        let handle = allocator.allocate().unwrap();
        allocator.init_data(&handle, TEST_PROC, i).unwrap();
        handles.push(handle);
    }
    assert_eq!(allocator.pool_count(), 2);

    for (i, handle) in handles.iter().enumerate() {
        let slot = i % X86_64_POOL_SIZE;
        assert_eq!(allocator.data_to_code(handle), Ok(slot * X86_64_CODE_SIZE));

        let data = allocator.data(handle).unwrap();
        assert_eq!(data.proc_, TEST_PROC);
        // The thunk replaces the window handle argument (0x1234) with the index.
        assert_eq!(data.forward_first_argument(0x1234), i as u64);
    }

    // The first pool's page is released with its last slot (index 314).
    for (i, handle) in handles.iter().enumerate() {
        assert_eq!(allocator.free(handle), Ok(i == X86_64_POOL_SIZE - 1));
    }
    assert_eq!(allocator.pool_count(), 1);
    assert_eq!(
        allocator.data(&handles[0]),
        Err(AtlThunkError::InvalidHandle)
    );
    assert!(allocator.process_detach());
    assert_eq!(allocator.pool_count(), 0);
}

#[test]
fn single_slot_pool_is_released_by_its_only_free() {
    let mut allocator = ThunkAllocator::new(4096).unwrap();
    let handle = allocator.allocate().unwrap();
    assert_eq!(allocator.pool_count(), 1);

    assert_eq!(allocator.free(&handle), Ok(true));
    assert_eq!(allocator.pool_count(), 0);
}

#[test]
fn full_pool_releases_only_after_its_last_slot_is_freed() {
    let mut allocator = ThunkAllocator::new(16).unwrap();
    let handles: Vec<_> = (0..256).map(|_| allocator.allocate().unwrap()).collect();

    for handle in &handles[..255] {
        assert_eq!(allocator.free(handle), Ok(false));
    }
    assert_eq!(allocator.pool_count(), 1);
    assert_eq!(allocator.free(&handles[255]), Ok(true));
    assert_eq!(allocator.pool_count(), 0);
}

#[test]
fn freed_slots_are_not_reused() {
    let mut allocator = ThunkAllocator::new(X86_64_CODE_SIZE).unwrap();
    let first = allocator.allocate().unwrap();
    assert_eq!(allocator.free(&first), Ok(false));

    let second = allocator.allocate().unwrap();
    assert_eq!(allocator.data_to_code(&second), Ok(X86_64_CODE_SIZE));
}

#[test]
fn repeated_and_foreign_handles_are_rejected() {
    let mut owner = ThunkAllocator::new(X86_64_CODE_SIZE).unwrap();
    let mut other = ThunkAllocator::new(X86_64_CODE_SIZE).unwrap();
    let handle = owner.allocate().unwrap();

    assert_eq!(
        other.data_to_code(&handle),
        Err(AtlThunkError::InvalidHandle)
    );
    assert_eq!(
        other.init_data(&handle, 1, 2),
        Err(AtlThunkError::InvalidHandle)
    );
    assert_eq!(other.free(&handle), Err(AtlThunkError::InvalidHandle));

    assert_eq!(owner.free(&handle), Ok(false));
    assert_eq!(owner.free(&handle), Err(AtlThunkError::InvalidHandle));
    assert_eq!(
        owner.init_data(&handle, 1, 2),
        Err(AtlThunkError::InvalidHandle)
    );
    assert_eq!(
        owner.data_to_code(&handle),
        Err(AtlThunkError::InvalidHandle)
    );
}

#[test]
fn process_detach_releases_only_the_idle_current_pool() {
    let mut allocator = ThunkAllocator::new(16).unwrap();
    let retired: Vec<_> = (0..256).map(|_| allocator.allocate().unwrap()).collect();
    // The 257th allocation opens a new pool, which becomes the current pool.
    let current = allocator.allocate().unwrap();
    assert_eq!(allocator.pool_count(), 2);

    assert!(!allocator.process_detach());
    assert_eq!(allocator.free(&current), Ok(false));
    assert!(allocator.process_detach());
    // DllMain only releases current_pool, so the retired pool stays held.
    assert_eq!(allocator.pool_count(), 1);
    assert_eq!(allocator.free(&retired[0]), Ok(false));
    assert!(!allocator.process_detach());
}
