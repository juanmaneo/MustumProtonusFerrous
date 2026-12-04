//! Source-derived tests for Wine's default `DllMain` implementation.

use super::*;

#[test]
fn process_attach_requests_disabling_thread_library_calls() {
    // Wine 11.22 libs/winecrt0/dll_main.c calls DisableThreadLibraryCalls(inst)
    // exactly when reason == DLL_PROCESS_ATTACH.
    let effects = dll_entry_point(0x1234, DLL_PROCESS_ATTACH, usize::MAX);
    assert!(effects.return_value);
    assert_eq!(effects.disable_thread_library_calls, Some(0x1234));
}

#[test]
fn every_non_attach_reason_skips_disabling_thread_library_calls() {
    // Derived from the source's equality check; the reserved pointer is unused.
    for reason in [0, 2, u32::MAX] {
        let effects = dll_entry_point(0x1234, reason, 0);
        assert!(effects.return_value);
        assert_eq!(effects.disable_thread_library_calls, None);
    }
}

#[test]
fn process_attach_still_requests_the_call_for_a_null_instance() {
    // The C body does not validate inst before passing it to the API.
    let effects = dll_entry_point(0, DLL_PROCESS_ATTACH, 0);
    assert_eq!(effects.disable_thread_library_calls, Some(0));
}
