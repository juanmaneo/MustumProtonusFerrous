use mpf_powrprof::*;

#[test]
fn legacy_scheme_stubs_report_file_not_found() {
    for result in [
        delete_pwr_scheme(),
        enum_pwr_schemes(),
        get_active_pwr_scheme(),
        read_global_pwr_policy(),
        read_processor_pwr_scheme(),
        read_pwr_scheme(),
        set_active_pwr_scheme(),
    ] {
        assert_eq!(
            result,
            Err(PowerError::FileNotFound),
            "legacy scheme operations should report file not found"
        );
    }
}

#[test]
fn legacy_writers_report_not_implemented() {
    for result in [
        write_global_pwr_policy(),
        write_processor_pwr_scheme(),
        write_pwr_scheme(),
    ] {
        assert_eq!(
            result,
            Err(PowerError::CallNotImplemented),
            "legacy writers should report not implemented"
        );
    }
}

#[test]
fn modern_read_stubs_report_not_implemented() {
    for result in [
        power_get_active_scheme(),
        power_read_dc_value(),
        power_read_friendly_name(),
        power_enumerate(),
    ] {
        assert_eq!(
            result,
            Err(PowerError::CallNotImplemented),
            "modern read stubs should report not implemented"
        );
    }
}

#[test]
fn successful_stubs_return_success() {
    for result in [
        power_set_active_scheme(),
        power_read_ac_value_index(),
        power_write_ac_value_index(),
        power_unregister_suspend_resume_notification(),
        power_setting_unregister_notification(),
    ] {
        assert_eq!(result, Ok(()), "Wine's success stub should succeed");
    }
}

#[test]
fn notification_stubs_return_wine_handle() {
    assert_eq!(
        power_register_suspend_resume_notification(),
        0xdead_beef,
        "suspend notification should return Wine's placeholder handle"
    );
    assert_eq!(
        power_setting_register_notification(),
        0xdead_beef,
        "setting notification should return Wine's placeholder handle"
    );
}

#[test]
fn platform_role_stubs_return_desktop() {
    assert_eq!(
        power_determine_platform_role(),
        1,
        "platform role should be desktop"
    );
    assert_eq!(
        power_determine_platform_role_ex(),
        1,
        "extended platform role should be desktop"
    );
}

#[test]
fn effective_mode_registration_reports_hresult() {
    assert_eq!(
        power_register_for_effective_power_mode_notifications(),
        Err(PowerError::NotImplemented),
        "effective mode registration should return E_NOTIMPL"
    );
}

#[test]
fn errors_expose_wine_codes_and_descriptions() {
    for (error, code, description) in [
        (
            PowerError::FileNotFound,
            2,
            "ERROR_FILE_NOT_FOUND (0x00000002)",
        ),
        (
            PowerError::CallNotImplemented,
            120,
            "ERROR_CALL_NOT_IMPLEMENTED (0x00000078)",
        ),
        (
            PowerError::NotImplemented,
            0x8000_4001,
            "E_NOTIMPL (0x80004001)",
        ),
        (
            PowerError::InvalidParameter,
            87,
            "ERROR_INVALID_PARAMETER (0x00000057)",
        ),
    ] {
        assert_eq!(error.code(), code, "error should expose Wine's code");
        assert_eq!(
            error.to_string(),
            description,
            "error should describe its code"
        );
    }
}

#[test]
fn boolean_stubs_return_wine_values() {
    assert!(
        !is_admin_override_active(),
        "administrator override should be inactive"
    );
    assert!(set_suspend_state(), "suspend stub should return true");
    assert!(
        !get_current_power_policies(),
        "policy stub should return false"
    );
}

#[test]
fn missing_spindown_output_is_rejected_without_writing() {
    let mut output = 42;
    assert_eq!(
        get_pwr_disk_spindown_range(None, None, Some(&mut output), None),
        Err(PowerError::InvalidParameter),
        "missing minimum should fail"
    );
    assert_eq!(
        get_pwr_disk_spindown_range(None, None, None, Some(&mut output)),
        Err(PowerError::InvalidParameter),
        "missing maximum should fail"
    );
    assert_eq!(output, 42, "invalid calls should leave outputs untouched");
}

#[test]
fn spindown_outputs_receive_defaults() {
    let (mut max, mut min) = (0, 0);
    get_pwr_disk_spindown_range(None, None, Some(&mut max), Some(&mut min))
        .expect("both outputs should be accepted");
    assert_eq!(
        (max, min),
        (3600, 3),
        "missing registry values should use defaults"
    );
}
