//! Source-derived regressions for modeled suspend/resume count transitions.
//!
//! Wine tag `wine-11.22`: `server/thread.c:929-951,1894-1916` and
//! `dlls/ntdll/unix/thread.c:1748-1782`. The limit is defined in
//! `include/winnt.h:2506`; the overflow status in `include/ntstatus.h:352`.
//! These tests exercise only the public state model, not a Wine binary, NT
//! thread creation, host scheduling, signals, context capture or wakeups.

use std::error::Error;

use mpf_ntdll::ntstatus::{STATUS_ACCESS_DENIED, STATUS_SUCCESS, STATUS_SUSPEND_COUNT_EXCEEDED};
use mpf_ntdll::thread::{
    Thread, ThreadBasicInformation, ThreadCreateFlags, ThreadError, ThreadQueryBuffer,
    ThreadSetBuffer, ThreadState,
};

const CLASS_SUSPEND_COUNT: u32 = 35;
const SUSPEND_COUNT_LEN: usize = std::mem::size_of::<u32>();
const MAXIMUM_SUSPEND_COUNT: u32 = 127;

fn query_suspend_count(thread: &Thread) -> u32 {
    let mut output = [0xcc_u8; SUSPEND_COUNT_LEN];
    let reported_length = thread
        .query_information(CLASS_SUSPEND_COUNT, ThreadQueryBuffer::Data(&mut output))
        .expect("ThreadSuspendCount should accept exactly one ULONG");
    assert_eq!(
        reported_length, 0,
        "Wine leaves ret_len untouched for ThreadSuspendCount"
    );
    u32::from_ne_bytes(output)
}

#[test]
fn suspend_increments_and_returns_the_previous_count() {
    let mut thread = Thread::new(ThreadCreateFlags::from_bits(0));
    assert_eq!(query_suspend_count(&thread), 0, "the initial count is zero");

    assert_eq!(thread.suspend(), Ok(0), "the first suspend reports zero");
    assert_eq!(
        query_suspend_count(&thread),
        1,
        "the first suspend stores one"
    );
    assert_eq!(thread.suspend(), Ok(1), "a nested suspend reports one");
    assert_eq!(
        query_suspend_count(&thread),
        2,
        "a nested suspend stores two"
    );
}

#[test]
fn resume_decrements_one_reference_and_returns_the_previous_count() {
    let mut thread = Thread::new(ThreadCreateFlags::from_bits(0)).with_suspend_count(2);

    assert_eq!(thread.resume(), 2, "resume reports the old nested count");
    assert_eq!(
        query_suspend_count(&thread),
        1,
        "resume removes only one reference"
    );
    assert_eq!(thread.resume(), 1, "the final resume reports one");
    assert_eq!(
        query_suspend_count(&thread),
        0,
        "the final resume stores zero"
    );
}

#[test]
fn resume_at_zero_is_a_successful_no_op() {
    let mut thread = Thread::new(ThreadCreateFlags::from_bits(0));
    let before = thread.clone();

    for _attempt in 0..3 {
        assert_eq!(thread.resume(), 0, "resume at zero reports zero");
        assert_eq!(
            thread, before,
            "resume at zero must not underflow or mutate state"
        );
    }
}

#[test]
fn create_suspended_initial_count_participates_in_transitions() {
    let mut thread = Thread::new(ThreadCreateFlags::CREATE_SUSPENDED);
    assert_eq!(
        query_suspend_count(&thread),
        1,
        "CREATE_SUSPENDED starts at one"
    );

    assert_eq!(
        thread.suspend(),
        Ok(1),
        "suspend uses the constructor's count"
    );
    assert_eq!(
        thread.resume(),
        2,
        "resume removes the nested suspend first"
    );
    assert_eq!(
        query_suspend_count(&thread),
        1,
        "the initial reference remains"
    );
    assert_eq!(
        thread.resume(),
        1,
        "another resume removes the initial reference"
    );
    assert_eq!(
        query_suspend_count(&thread),
        0,
        "the initial reference is removed"
    );
}

#[test]
fn nested_counts_round_trip_through_the_full_supported_range() {
    let mut thread = Thread::new(ThreadCreateFlags::from_bits(0));
    let before = thread.clone();

    for previous_count in 0..MAXIMUM_SUSPEND_COUNT {
        assert_eq!(
            thread.suspend(),
            Ok(previous_count),
            "suspend reports its old count"
        );
        assert_eq!(
            query_suspend_count(&thread),
            previous_count + 1,
            "every supported increment is visible to ThreadSuspendCount"
        );
    }
    for previous_count in (1..=MAXIMUM_SUSPEND_COUNT).rev() {
        assert_eq!(
            thread.resume(),
            previous_count,
            "resume reports its old count"
        );
        assert_eq!(
            query_suspend_count(&thread),
            previous_count - 1,
            "every decrement is visible to ThreadSuspendCount"
        );
    }
    assert_eq!(
        thread, before,
        "balanced transitions restore the entire model"
    );
}

#[test]
fn maximum_count_rejects_suspend_without_mutation_and_can_be_resumed() {
    let mut thread =
        Thread::new(ThreadCreateFlags::from_bits(0)).with_suspend_count(MAXIMUM_SUSPEND_COUNT - 1);
    assert_eq!(
        thread.suspend(),
        Ok(MAXIMUM_SUSPEND_COUNT - 1),
        "the count may reach 127"
    );
    let at_maximum = thread.clone();

    for _attempt in 0..2 {
        let error = thread.suspend().expect_err("suspend at 127 must fail");
        assert_eq!(
            error,
            ThreadError::SuspendCountExceeded,
            "the count limit is typed"
        );
        assert_eq!(
            error.status(),
            STATUS_SUSPEND_COUNT_EXCEEDED,
            "Wine reports 0xC000004A"
        );
        assert_eq!(
            thread, at_maximum,
            "a failed suspend must preserve the entire model"
        );
        assert_eq!(
            query_suspend_count(&thread),
            127,
            "failure must not increment or clamp"
        );
    }

    assert_eq!(thread.resume(), 127, "the maximum count remains resumable");
    assert_eq!(
        thread.suspend(),
        Ok(126),
        "resume makes room for another suspend"
    );
    assert_eq!(
        thread, at_maximum,
        "recovery returns to exactly the maximum snapshot"
    );
}

#[test]
fn oversized_snapshots_are_preserved_rejected_by_suspend_and_decremented_by_resume() {
    for supplied_count in [128_u32, 0x1234_5678, u32::MAX] {
        let mut thread =
            Thread::new(ThreadCreateFlags::CREATE_SUSPENDED).with_suspend_count(supplied_count);
        let before = thread.clone();
        assert_eq!(
            query_suspend_count(&thread),
            supplied_count,
            "snapshots are not clamped"
        );

        assert_eq!(
            thread.suspend(),
            Err(ThreadError::SuspendCountExceeded),
            "suspend rejects every snapshot above Wine's maximum without overflow"
        );
        assert_eq!(
            thread, before,
            "rejected oversized snapshots must not change"
        );
        assert_eq!(
            thread.resume(),
            supplied_count,
            "resume returns the full supplied ULONG"
        );
        assert_eq!(
            query_suspend_count(&thread),
            supplied_count - 1,
            "resume decrements oversized snapshots by one, without clamping"
        );
    }
}

#[test]
fn terminated_suspend_is_access_denied_before_checking_the_count_limit() {
    for supplied_count in [0_u32, 1, 126, 127, 128, u32::MAX] {
        let mut thread = Thread::new(ThreadCreateFlags::from_bits(0))
            .with_suspend_count(supplied_count)
            .with_state(ThreadState::Terminated);
        let before = thread.clone();
        let error = thread
            .suspend()
            .expect_err("a terminated thread cannot be suspended");

        assert_eq!(
            error,
            ThreadError::Terminated,
            "termination takes precedence over the count limit"
        );
        assert_eq!(
            error.status(),
            STATUS_ACCESS_DENIED,
            "Wine rejects terminated suspend with access denied"
        );
        assert_eq!(
            thread, before,
            "terminated suspend must preserve every snapshot field"
        );
        assert_eq!(
            query_suspend_count(&thread),
            supplied_count,
            "the rejected count remains queryable"
        );
    }
}

#[test]
fn terminated_resume_decrements_without_resurrecting_or_changing_exit_status() {
    for supplied_count in [0_u32, 1, 2, 127, 128, u32::MAX] {
        let mut thread = Thread::new(ThreadCreateFlags::HIDE_FROM_DEBUGGER)
            .with_basic_information(ThreadBasicInformation {
                exit_status: STATUS_ACCESS_DENIED,
                ..ThreadBasicInformation::default()
            })
            .with_suspend_count(supplied_count)
            .with_state(ThreadState::Terminated);
        let expected_count = supplied_count.saturating_sub(1);
        let expected = thread.clone().with_suspend_count(expected_count);

        assert_eq!(
            thread.resume(),
            supplied_count,
            "Wine allows resume even after termination"
        );
        assert_eq!(
            query_suspend_count(&thread),
            expected_count,
            "terminated resume still updates the count"
        );
        assert_eq!(
            thread, expected,
            "resume must not resurrect the thread or rewrite its exit code"
        );
        assert_eq!(
            thread.suspend(),
            Err(ThreadError::Terminated),
            "resuming a terminated model must not make it suspendable"
        );
    }
}

#[test]
fn running_suspend_uses_lifecycle_instead_of_the_exit_status_snapshot() {
    for exit_status in [STATUS_SUCCESS, 0x0000_0103, STATUS_ACCESS_DENIED] {
        let mut thread = Thread::new(ThreadCreateFlags::from_bits(0)).with_basic_information(
            ThreadBasicInformation {
                exit_status,
                ..ThreadBasicInformation::default()
            },
        );
        let before = thread.clone();

        assert_eq!(
            thread.suspend(),
            Ok(0),
            "the exit-code snapshot does not imply termination"
        );
        assert_eq!(
            thread.resume(),
            1,
            "the suspended running model can be resumed"
        );
        assert_eq!(
            thread, before,
            "transitions must not rewrite an exit-code snapshot"
        );
    }
}

#[test]
fn transitions_preserve_information_flags_and_running_lifecycle() {
    let mut thread = Thread::new(
        ThreadCreateFlags::CREATE_SUSPENDED
            | ThreadCreateFlags::HIDE_FROM_DEBUGGER
            | ThreadCreateFlags::SKIP_THREAD_ATTACH
            | ThreadCreateFlags::SKIP_LOADER_INIT
            | ThreadCreateFlags::BYPASS_PROCESS_FREEZE
            | ThreadCreateFlags::from_bits(0x8000_0000),
    )
    .with_basic_information(ThreadBasicInformation {
        exit_status: 0x0000_0103,
        teb_base_address: 0x1234,
        client_process_id: 42,
        client_thread_id: 43,
        affinity_mask: 3,
        priority: 7,
        base_priority: -2,
    })
    .with_win32_start_address(0x5678);
    thread
        .set_priority_boost_disabled(ThreadSetBuffer::Data(&1_u32.to_le_bytes()))
        .expect("the model should accept a DWORD priority-boost setting");
    let before = thread.clone();
    let suspended = before.clone().with_suspend_count(2);

    assert_eq!(
        thread.suspend(),
        Ok(1),
        "suspend uses the initial reference"
    );
    assert_eq!(
        thread, suspended,
        "suspending must change only the count, not lifecycle or information"
    );
    assert_eq!(thread.resume(), 2, "resume reports the nested count");
    assert_eq!(
        thread, before,
        "resuming must preserve flags and all unrelated information"
    );
}

#[test]
fn transition_errors_expose_documented_status_and_display_without_a_source() {
    let exceeded = ThreadError::SuspendCountExceeded;
    assert_eq!(
        exceeded.status(),
        STATUS_SUSPEND_COUNT_EXCEEDED,
        "count overflow has Wine's status"
    );
    assert_eq!(
        exceeded.to_string(),
        "the suspend count is at or above 127",
        "the error explains the count limit"
    );
    assert!(
        exceeded.source().is_none(),
        "a modeled count error has no host error source"
    );

    let terminated = ThreadError::Terminated;
    assert_eq!(
        terminated.status(),
        STATUS_ACCESS_DENIED,
        "terminated suspend uses the existing access-denied status"
    );
    assert_eq!(
        terminated.to_string(),
        "a terminated thread cannot be suspended",
        "the error identifies the forbidden operation"
    );
    assert!(
        terminated.source().is_none(),
        "a lifecycle rejection has no host error source"
    );
}
