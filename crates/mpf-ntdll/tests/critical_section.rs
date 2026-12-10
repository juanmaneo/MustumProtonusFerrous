//! Conformance tests for public critical-section queries.

use mpf_ntdll::critical_section::CriticalSection;
use std::sync::Arc;

#[test]
fn unlocked_section_is_not_owned_by_current_thread() {
    let critical_section = CriticalSection::new();

    assert!(
        !critical_section.is_locked_by_current_thread(),
        "an unlocked critical section has no current-thread owner"
    );
}

#[test]
fn recursive_owner_remains_reported_until_the_final_release() {
    let critical_section = CriticalSection::new();
    let outer_guard = critical_section.enter();
    let inner_guard = critical_section.enter();

    assert!(
        critical_section.is_locked_by_current_thread(),
        "the acquiring thread should be reported as the owner"
    );

    drop(inner_guard);
    assert!(
        critical_section.is_locked_by_current_thread(),
        "releasing one recursive acquisition should leave the thread as owner"
    );

    drop(outer_guard);
    assert!(
        !critical_section.is_locked_by_current_thread(),
        "the final release should clear the current-thread ownership"
    );
}

#[test]
fn another_thread_is_not_reported_as_the_owner() {
    let critical_section = Arc::new(CriticalSection::new());
    let owner_guard = critical_section.enter();
    let other_section = Arc::clone(&critical_section);
    let other_thread = std::thread::spawn(move || other_section.is_locked_by_current_thread());

    assert!(
        !other_thread
            .join()
            .expect("the non-owner query thread should complete"),
        "a different thread should not be reported as the owner"
    );
    assert!(
        critical_section.is_locked_by_current_thread(),
        "the owning thread should remain reported as the owner"
    );

    drop(owner_guard);
}
