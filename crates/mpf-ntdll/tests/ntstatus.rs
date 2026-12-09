use mpf_ntdll::ntstatus::{
    is_success, is_warning, severity, STATUS_ALLOTTED_SPACE_EXCEEDED, STATUS_BUFFER_OVERFLOW,
    STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_HANDLE, STATUS_SOME_NOT_MAPPED, STATUS_SUCCESS,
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
