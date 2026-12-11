//! Public integration tests for Wine's `NtQuerySemaphore` basic-information query.

use mpf_ntdll::ntstatus::{STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS};
use mpf_ntdll::sync::{
    Semaphore, SemaphoreBasicInformation, SyncError, SEMAPHORE_BASIC_INFORMATION_CLASS,
    SEMAPHORE_BASIC_INFORMATION_SIZE,
};

const BASIC: usize = SEMAPHORE_BASIC_INFORMATION_SIZE;

#[test]
fn basic_information_reports_current_and_maximum_counts_without_mutation() {
    assert_eq!(BASIC, 8, "the information record contains two ULONGs");
    let semaphore = Semaphore::new(3, 7).expect("3 <= 7 is a valid semaphore");
    let mut return_length = usize::MAX;

    assert_eq!(
        semaphore.query_basic_information(
            SEMAPHORE_BASIC_INFORMATION_CLASS,
            BASIC,
            Some(&mut return_length),
        ),
        Ok(SemaphoreBasicInformation {
            current_count: 3,
            maximum_count: 7,
        })
    );
    assert_eq!(return_length, BASIC);
    assert_eq!(semaphore.current_count(), 3);
    assert_eq!(semaphore.maximum_count(), 7);

    assert_eq!(
        semaphore.query_basic_information(SEMAPHORE_BASIC_INFORMATION_CLASS, BASIC, None),
        Ok(SemaphoreBasicInformation {
            current_count: 3,
            maximum_count: 7,
        })
    );
    assert_eq!(semaphore.current_count(), 3);
    assert_eq!(semaphore.maximum_count(), 7);
}

#[test]
fn query_rejects_invalid_class_before_checking_buffer_length() {
    let semaphore = Semaphore::new(2, 5).expect("2 <= 5 is a valid semaphore");
    let mut return_length = usize::MAX;

    let error = semaphore
        .query_basic_information(u32::MAX, 0, Some(&mut return_length))
        .expect_err("an unsupported class is rejected before the buffer length");
    assert_eq!(error, SyncError::InvalidInfoClass);
    assert_eq!(error.status(), STATUS_INVALID_INFO_CLASS);
    assert_eq!(return_length, usize::MAX);
    assert_eq!(semaphore.current_count(), 2);
    assert_eq!(semaphore.maximum_count(), 5);
}

#[test]
fn query_requires_exact_length_and_only_sets_return_length_on_success() {
    let semaphore = Semaphore::new(1, 4).expect("1 <= 4 is a valid semaphore");
    let mut return_length = usize::MAX;

    for buffer_length in [BASIC - 1, BASIC + 1] {
        let error = semaphore
            .query_basic_information(
                SEMAPHORE_BASIC_INFORMATION_CLASS,
                buffer_length,
                Some(&mut return_length),
            )
            .expect_err("Wine requires the exact basic-information size");
        assert_eq!(error, SyncError::InfoLengthMismatch);
        assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
        assert_eq!(return_length, usize::MAX);
        assert_eq!(semaphore.current_count(), 1);
        assert_eq!(semaphore.maximum_count(), 4);
    }

    assert_eq!(
        semaphore.query_basic_information(
            SEMAPHORE_BASIC_INFORMATION_CLASS,
            BASIC,
            Some(&mut return_length),
        ),
        Ok(SemaphoreBasicInformation {
            current_count: 1,
            maximum_count: 4,
        })
    );
    assert_eq!(return_length, BASIC);
    assert_eq!(semaphore.current_count(), 1);
    assert_eq!(semaphore.maximum_count(), 4);
}
