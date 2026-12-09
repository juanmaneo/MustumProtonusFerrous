use mpf_ntdll::ntstatus::{
    is_success, is_warning, severity, STATUS_BUFFER_OVERFLOW, STATUS_BUFFER_TOO_SMALL,
    STATUS_INVALID_HANDLE, STATUS_SUCCESS,
};

#[test]
fn severity_bits() {
    assert!(is_success(STATUS_SUCCESS));
    assert!(!is_success(STATUS_INVALID_HANDLE));
    assert!(is_warning(STATUS_BUFFER_OVERFLOW));
    assert_eq!(severity(STATUS_BUFFER_TOO_SMALL), 3);
}
