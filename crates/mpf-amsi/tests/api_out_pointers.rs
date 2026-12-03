//! Public-API tests for the `main.c` entry points that store through an out pointer.
//! Each `try_*` function models the C body with a non-NULL pointer and with a NULL one.

use mpf_amsi::{
    try_amsi_initialize, try_amsi_open_session, try_amsi_scan_buffer, try_amsi_scan_string,
    NullOutPointer, AMSI_RESULT_NOT_DETECTED, FAKE_HANDLE, S_OK,
};

#[test]
fn open_session_stores_fake_handle_through_non_null_pointer() {
    // dlls/amsi/main.c: AmsiOpenSession stores (HAMSISESSION)0xdeadbeef and returns S_OK.
    let mut session = 0;
    assert_eq!(try_amsi_open_session(Some(&mut session)), Ok(S_OK));
    assert_eq!(session, FAKE_HANDLE);
}

#[test]
fn scan_string_stores_not_detected_through_non_null_pointer() {
    // dlls/amsi/main.c: AmsiScanString stores AMSI_RESULT_NOT_DETECTED and returns S_OK.
    let mut result = 0;
    assert_eq!(try_amsi_scan_string(Some(&mut result)), Ok(S_OK));
    assert_eq!(result, AMSI_RESULT_NOT_DETECTED);
}

#[test]
fn every_out_pointer_entry_point_reports_null_as_a_fault() {
    // main.c dereferences each out pointer without a NULL check.
    assert_eq!(try_amsi_initialize(None), Err(NullOutPointer));
    assert_eq!(try_amsi_open_session(None), Err(NullOutPointer));
    assert_eq!(try_amsi_scan_buffer(None), Err(NullOutPointer));
    assert_eq!(try_amsi_scan_string(None), Err(NullOutPointer));
}
