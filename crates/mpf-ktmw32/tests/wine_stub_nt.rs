//! `WineStubNt` mirrors the Wine 11.22 ntdll transaction stubs in `dlls/ntdll/unix/sync.c`:
//! `NtCreateTransaction` writes handle 1, `NtCommitTransaction` succeeds and
//! `NtRollbackTransaction` returns `STATUS_ACCESS_VIOLATION`.

use mpf_ktmw32::{
    commit_transaction, create_transaction, rollback_transaction, Nt, WineStubNt, INFINITE,
    INVALID_HANDLE_VALUE,
};

#[test]
fn create_returns_handle_one_without_error() {
    let mut nt = WineStubNt::default();
    let handle = create_transaction(&mut nt, None, None, 0, 0, 0, INFINITE, None);
    assert_eq!(handle, 1, "the Wine stub writes handle 1");
    assert_ne!(handle, INVALID_HANDLE_VALUE);
    assert_eq!(nt.last_error, None, "success must not set the last error");
}

#[test]
fn commit_succeeds_without_error() {
    let mut nt = WineStubNt::default();
    assert!(commit_transaction(&mut nt, 1), "the Wine stub commits");
    assert_eq!(nt.last_error, None, "success must not set the last error");
}

#[test]
fn rollback_fails_with_error_noaccess() {
    let mut nt = WineStubNt::default();
    assert!(!rollback_transaction(&mut nt, 1), "the Wine stub fails");
    assert_eq!(
        nt.last_error,
        Some(998),
        "STATUS_ACCESS_VIOLATION maps to ERROR_NOACCESS"
    );
}

#[test]
fn invalid_handle_status_maps_to_error_invalid_handle() {
    let mut nt = WineStubNt::default();
    let status = i32::from_ne_bytes(0xC000_0008_u32.to_ne_bytes());
    assert_eq!(
        nt.nt_status_to_dos_error(status),
        6,
        "STATUS_INVALID_HANDLE must map to ERROR_INVALID_HANDLE"
    );
}

#[test]
fn unmapped_status_maps_to_mr_mid_not_found() {
    let mut nt = WineStubNt::default();
    let status = i32::from_ne_bytes(0xC123_4567_u32.to_ne_bytes());
    assert_eq!(
        nt.nt_status_to_dos_error(status),
        317,
        "an unknown status maps to ERROR_MR_MID_NOT_FOUND"
    );
}

#[test]
fn zero_and_dos_flagged_statuses_pass_through() {
    let mut nt = WineStubNt::default();
    assert_eq!(nt.nt_status_to_dos_error(0), 0);
    assert_eq!(nt.nt_status_to_dos_error(0x2000_0001), 0x2000_0001);
}

#[test]
fn success_preserves_existing_last_error() {
    let mut nt = WineStubNt::default();
    nt.set_last_error(1234);
    assert!(commit_transaction(&mut nt, 0), "Wine ignores the handle");
    assert_eq!(nt.last_error, Some(1234), "success preserves last error");
}

#[test]
fn checked_status_preserves_native_and_mapped_errors() {
    use mpf_ktmw32::{check_ntstatus, NtStatusError};
    let mut nt = WineStubNt::default();
    let status = i32::from_ne_bytes(0xC000_0005_u32.to_ne_bytes());
    assert_eq!(
        check_ntstatus(&mut nt, status),
        Err(NtStatusError {
            status,
            win32_error: 998
        }),
        "both error codes must reach the caller"
    );
}

#[test]
fn low_word_statuses_keep_their_low_word() {
    let mut nt = WineStubNt::default();
    assert_eq!(nt.nt_status_to_dos_error(0xC001_0002_u32 as i32), 2);
    assert_eq!(nt.nt_status_to_dos_error(0x8007_0005_u32 as i32), 5);
    assert_eq!(nt.nt_status_to_dos_error(0xC007_0003_u32 as i32), 3);
}

#[test]
fn d_prefixed_status_maps_like_its_c_prefixed_twin() {
    let mut nt = WineStubNt::default();
    assert_eq!(
        nt.nt_status_to_dos_error(0xD000_0005_u32 as i32),
        998,
        "0xd... is normalized to 0xc... before mapping"
    );
}

#[test]
fn status_error_display_names_both_codes() {
    use mpf_ktmw32::NtStatusError;
    let error = NtStatusError {
        status: i32::from_ne_bytes(0xC000_0005_u32.to_ne_bytes()),
        win32_error: 998,
    };
    assert_eq!(
        error.to_string(),
        "NT status 0xc0000005, Win32 error 998",
        "the text must show the NT status and the Win32 error"
    );
}
