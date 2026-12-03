use mpf_wlanapi::{enum_interfaces, InterfaceList, ERROR_INVALID_HANDLE, ERROR_INVALID_PARAMETER};

#[test]
fn enum_interfaces_returns_wines_empty_interface_list() {
    assert_eq!(
        enum_interfaces(true, false, true, true),
        Ok(InterfaceList {
            number_of_items: 0,
            index: 0,
        })
    );
}

#[test]
fn enum_interfaces_reports_parameter_errors_before_handle_lookup() {
    assert_eq!(
        enum_interfaces(false, false, true, false),
        Err(ERROR_INVALID_PARAMETER)
    );
    assert_eq!(
        enum_interfaces(true, true, true, false),
        Err(ERROR_INVALID_PARAMETER)
    );
    assert_eq!(
        enum_interfaces(true, false, false, false),
        Err(ERROR_INVALID_PARAMETER)
    );
    assert_eq!(
        enum_interfaces(true, false, true, false),
        Err(ERROR_INVALID_HANDLE)
    );
}
