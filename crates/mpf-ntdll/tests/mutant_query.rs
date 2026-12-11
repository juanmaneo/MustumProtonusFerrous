//! Public integration tests for Wine's `NtQueryMutant` basic-information query.

use mpf_ntdll::ntstatus::{STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS};
use mpf_ntdll::sync::{
    MutantBasicInformation, Mutex, SyncError, ThreadId, MUTANT_BASIC_INFORMATION_CLASS,
    MUTANT_BASIC_INFORMATION_SIZE,
};

const BASIC: usize = MUTANT_BASIC_INFORMATION_SIZE;
const OWNER: ThreadId = ThreadId(1);
const OTHER: ThreadId = ThreadId(2);

#[test]
fn basic_information_reports_unowned_caller_owned_and_other_owned_states() {
    assert_eq!(
        BASIC, 8,
        "LONG and two BOOLEANs occupy an 8-byte ABI record"
    );

    let unowned = Mutex::new(None);
    let unowned_before = unowned.clone();
    let mut return_length = usize::MAX;
    assert_eq!(
        unowned.query_basic_information(
            MUTANT_BASIC_INFORMATION_CLASS,
            BASIC,
            OWNER,
            Some(&mut return_length),
        ),
        Ok(MutantBasicInformation {
            current_count: 1,
            owned_by_caller: false,
            abandoned_state: false,
        })
    );
    assert_eq!(return_length, BASIC);
    assert_eq!(unowned, unowned_before, "queries do not mutate the mutant");

    let caller_owned = Mutex::new(Some(OWNER));
    let caller_owned_before = caller_owned.clone();
    assert_eq!(
        caller_owned.query_basic_information(MUTANT_BASIC_INFORMATION_CLASS, BASIC, OWNER, None,),
        Ok(MutantBasicInformation {
            current_count: 0,
            owned_by_caller: true,
            abandoned_state: false,
        })
    );
    assert_eq!(caller_owned, caller_owned_before);

    let other_owned = Mutex::new(Some(OTHER));
    let other_owned_before = other_owned.clone();
    assert_eq!(
        other_owned.query_basic_information(MUTANT_BASIC_INFORMATION_CLASS, BASIC, OWNER, None,),
        Ok(MutantBasicInformation {
            current_count: 0,
            owned_by_caller: false,
            abandoned_state: false,
        })
    );
    assert_eq!(other_owned, other_owned_before);
}

#[test]
fn basic_information_reports_abandoned_state_without_consuming_it() {
    let mut mutant = Mutex::new(Some(OWNER));
    assert!(mutant.abandon(OWNER));
    let before = mutant.clone();
    let mut return_length = 0;

    assert_eq!(
        mutant.query_basic_information(
            MUTANT_BASIC_INFORMATION_CLASS,
            BASIC,
            OWNER,
            Some(&mut return_length),
        ),
        Ok(MutantBasicInformation {
            current_count: 1,
            owned_by_caller: false,
            abandoned_state: true,
        })
    );
    assert_eq!(return_length, BASIC);
    assert_eq!(mutant, before, "querying does not clear abandonment");
}

#[test]
fn query_checks_class_before_exact_length_and_preserves_return_length_on_errors() {
    let mutant = Mutex::new(Some(OWNER));
    let before = mutant.clone();
    let mut return_length = usize::MAX;

    let error = mutant
        .query_basic_information(u32::MAX, 0, OWNER, Some(&mut return_length))
        .expect_err("an unsupported class is rejected before the buffer length");
    assert_eq!(error, SyncError::InvalidInfoClass);
    assert_eq!(error.status(), STATUS_INVALID_INFO_CLASS);
    assert_eq!(return_length, usize::MAX);

    for buffer_length in [0, BASIC - 1, BASIC + 1] {
        let error = mutant
            .query_basic_information(
                MUTANT_BASIC_INFORMATION_CLASS,
                buffer_length,
                OWNER,
                Some(&mut return_length),
            )
            .expect_err("Wine requires the exact basic-information size");
        assert_eq!(error, SyncError::InfoLengthMismatch);
        assert_eq!(error.status(), STATUS_INFO_LENGTH_MISMATCH);
        assert_eq!(return_length, usize::MAX);
    }

    assert_eq!(
        mutant, before,
        "validation failures do not mutate the mutant"
    );
}
