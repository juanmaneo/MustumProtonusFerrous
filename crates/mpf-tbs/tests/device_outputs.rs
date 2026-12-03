use mpf_tbs::{
    get_device_id_string_with_args, tbsi_context_create_with_args, tbsi_get_device_info_with_args,
    DeviceError,
};

#[test]
fn context_handle_is_untouched() {
    let mut handle = 42;
    assert_eq!(
        tbsi_context_create_with_args(Some(&99), Some(&mut handle)),
        Err(DeviceError::TpmNotFound),
        "context creation must report no TPM"
    );
    assert_eq!(handle, 42, "context creation must not write the handle");
}

#[test]
fn device_info_is_untouched() {
    let mut info = [0xab; 4];
    assert_eq!(
        tbsi_get_device_info_with_args(u32::MAX, Some(&mut info)),
        Err(DeviceError::TpmNotFound),
        "device info must report no TPM regardless of size"
    );
    assert_eq!(info, [0xab; 4], "device info must not write the buffer");
}

#[test]
fn device_id_outputs_are_untouched() {
    let (mut out, mut used, mut tpm) = ([0x1234], 42, -1);
    assert_eq!(
        get_device_id_string_with_args(Some(&mut out), 0, Some(&mut used), Some(&mut tpm)),
        Err(DeviceError::NotImplemented),
        "device ID must report not implemented"
    );
    assert_eq!(
        (out, used, tpm),
        ([0x1234], 42, -1),
        "device ID must not write any output"
    );
}

#[test]
fn null_arguments_do_not_change_errors() {
    assert_eq!(
        tbsi_context_create_with_args(None, None),
        Err(DeviceError::TpmNotFound),
        "null context arguments must not change the error"
    );
    assert_eq!(
        tbsi_get_device_info_with_args(0, None),
        Err(DeviceError::TpmNotFound),
        "null info must not change the error"
    );
    assert_eq!(
        get_device_id_string_with_args(None, 0, None, None),
        Err(DeviceError::NotImplemented),
        "null device ID arguments must not change the error"
    );
}
