use mpf_ntdll::ntstatus::{
    is_success, is_warning, severity, STATUS_ALLOTTED_SPACE_EXCEEDED, STATUS_BUFFER_OVERFLOW,
    STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_ACL, STATUS_INVALID_HANDLE,
    STATUS_INVALID_SECURITY_DESCR, STATUS_INVALID_SID, STATUS_REVISION_MISMATCH,
    STATUS_SOME_NOT_MAPPED, STATUS_SUCCESS, STATUS_UNKNOWN_REVISION,
};

#[test]
fn severity_bits() {
    assert!(is_success(STATUS_SUCCESS));
    assert!(!is_success(STATUS_INVALID_HANDLE));
    assert!(is_warning(STATUS_BUFFER_OVERFLOW));
    assert_eq!(severity(STATUS_BUFFER_TOO_SMALL), 3);
    assert_eq!(STATUS_SOME_NOT_MAPPED, 0x0000_0107);
    assert!(is_success(STATUS_SOME_NOT_MAPPED));
    assert_eq!(
        STATUS_ALLOTTED_SPACE_EXCEEDED,
        0xC000_0099u32.cast_signed(),
        "STATUS_ALLOTTED_SPACE_EXCEEDED should keep Wine's NTSTATUS value"
    );
}

#[test]
fn acl_status_codes_match_wine_ntstatus_values() {
    assert_eq!(STATUS_REVISION_MISMATCH, 0xC000_0059u32.cast_signed());
    assert_eq!(STATUS_INVALID_ACL, 0xC000_0077u32.cast_signed());
    assert_eq!(STATUS_INVALID_SID, 0xC000_0078u32.cast_signed());
}

#[test]
fn security_status_codes_match_wine_ntstatus_values() {
    assert_eq!(STATUS_UNKNOWN_REVISION, 0xC000_0058u32.cast_signed());
    assert_eq!(STATUS_INVALID_SECURITY_DESCR, 0xC000_0079u32.cast_signed());
}
