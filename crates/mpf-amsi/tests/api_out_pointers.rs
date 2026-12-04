//! Public-API tests for the `main.c` entry points that store through an out pointer.
//! Each `try_*` function models the C body with a non-NULL pointer and with a NULL one.

use mpf_amsi::{
    try_amsi_initialize, try_amsi_open_session, try_amsi_scan_buffer, try_amsi_scan_string,
    NullOutPointer, AMSI_RESULT_NOT_DETECTED, FAKE_HANDLE, S_OK,
};

#[test]
fn initialize_stores_fake_context_through_non_null_pointer() {
    let app_name = "amsi-test".encode_utf16().collect::<Vec<_>>();
    let mut context = 0;
    assert_eq!(
        try_amsi_initialize(Some(&app_name), Some(&mut context)),
        Ok(S_OK)
    );
    assert_eq!(context, FAKE_HANDLE);
}

#[test]
fn open_session_stores_fake_handle_through_non_null_pointer() {
    // dlls/amsi/main.c: AmsiOpenSession stores (HAMSISESSION)0xdeadbeef and returns S_OK.
    let mut session = 0;
    assert_eq!(try_amsi_open_session(0, Some(&mut session)), Ok(S_OK));
    assert_eq!(session, FAKE_HANDLE);
}

#[test]
fn scan_string_stores_not_detected_through_non_null_pointer() {
    // dlls/amsi/main.c: AmsiScanString stores AMSI_RESULT_NOT_DETECTED and returns S_OK.
    let mut result = 0;
    assert_eq!(
        try_amsi_scan_string(0, None, None, 0, Some(&mut result)),
        Ok(S_OK)
    );
    assert_eq!(result, AMSI_RESULT_NOT_DETECTED);
}

#[test]
fn scan_buffer_stores_not_detected_through_non_null_pointer() {
    let content_name = "eicar".encode_utf16().collect::<Vec<_>>();
    let mut result = 0;
    assert_eq!(
        try_amsi_scan_buffer(
            FAKE_HANDLE,
            Some(&b"EICAR"[..]),
            5,
            Some(&content_name),
            FAKE_HANDLE,
            Some(&mut result),
        ),
        Ok(S_OK)
    );
    assert_eq!(result, AMSI_RESULT_NOT_DETECTED);
}

#[test]
fn every_out_pointer_entry_point_reports_null_as_a_fault() {
    // main.c dereferences each out pointer without a NULL check.
    assert_eq!(try_amsi_initialize(None, None), Err(NullOutPointer));
    assert_eq!(try_amsi_open_session(0, None), Err(NullOutPointer));
    assert_eq!(
        try_amsi_scan_buffer(0, None, 0, None, 0, None),
        Err(NullOutPointer)
    );
    assert_eq!(
        try_amsi_scan_string(0, None, None, 0, None),
        Err(NullOutPointer)
    );
}
