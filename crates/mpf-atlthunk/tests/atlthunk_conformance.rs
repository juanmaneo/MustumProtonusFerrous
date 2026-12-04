//! Conformance cases seeded from Wine's `dlls/atlthunk/tests/atlthunk.c`.
//!
//! The model does not execute machine code, so the thunk call is modelled as
//! the first-argument replacement followed by the target procedure. The
//! remaining arguments are not replaced by the generated code.

use mpf_atlthunk::{AtlThunkError, ThunkAllocator};

const X86_64_CODE_SIZE: usize = 13;
const X86_64_POOL_SIZE: usize = 315;
const TEST_PROC: u64 = 0x4000_1000;
const WINDOW_HANDLE: u64 = 0x1234;

/// `test_proc` from `dlls/atlthunk/tests/atlthunk.c`, reached through a thunk
/// whose first argument has been replaced.
fn test_proc(hwnd: u64, msg: u64, wparam: u64, lparam: u64) -> u64 {
    assert_eq!(msg, 1);
    assert_eq!(wparam, 2);
    assert_eq!(lparam, 3);
    hwnd | 0x1000
}

/// `test_thunk_proc` from `dlls/atlthunk/tests/atlthunk.c`: 513 thunks span
/// two pools for the x86-64 encoding.
#[test]
fn test_thunk_proc() {
    let mut allocator = ThunkAllocator::new(X86_64_CODE_SIZE).expect("valid code size");
    let mut thunks = Vec::new();
    for i in 0..513u64 {
        let thunk = allocator.allocate().expect("allocation succeeds");
        allocator
            .init_data(&thunk, TEST_PROC, i)
            .expect("live handle");
        thunks.push(thunk);
    }
    assert_eq!(allocator.pool_count(), 2);

    for (i, thunk) in thunks.iter().enumerate() {
        allocator.data_to_code(thunk).expect("live handle");
        let data = allocator.data(thunk).expect("live handle");
        assert_eq!(data.proc_, TEST_PROC);
        let res = data.dispatch(
            WINDOW_HANDLE,
            1,
            2,
            3,
            |proc_, hwnd, msg, wparam, lparam| {
                assert_eq!(proc_, TEST_PROC);
                test_proc(hwnd, msg, wparam, lparam)
            },
        );
        assert_eq!(res, i as u64 | 0x1000);
    }

    for (i, thunk) in thunks.iter().enumerate() {
        let released_last_slot_of_first_pool = i == X86_64_POOL_SIZE - 1;
        assert_eq!(allocator.free(thunk), Ok(released_last_slot_of_first_pool));
    }
    assert_eq!(allocator.pool_count(), 1);
    assert_eq!(
        allocator.free(&thunks[0]),
        Err(AtlThunkError::InvalidHandle)
    );
    assert!(allocator.process_detach(false));
    assert_eq!(allocator.pool_count(), 0);
}
