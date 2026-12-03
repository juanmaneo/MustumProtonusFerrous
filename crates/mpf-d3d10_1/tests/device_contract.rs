use mpf_d3d10_1::{
    driver_type_name, feature_level_name, select_adapter_source, validate_device_args,
    AdapterSource, CreateDeviceError, E_FAIL, E_INVALIDARG,
};

#[test]
fn driver_type_names_match_wine_debug_strings() {
    assert_eq!(driver_type_name(0), "D3D10_DRIVER_TYPE_HARDWARE");
    assert_eq!(driver_type_name(1), "D3D10_DRIVER_TYPE_REFERENCE");
    assert_eq!(driver_type_name(2), "D3D10_DRIVER_TYPE_NULL");
    assert_eq!(driver_type_name(3), "D3D10_DRIVER_TYPE_SOFTWARE");
    assert_eq!(driver_type_name(5), "D3D10_DRIVER_TYPE_WARP");
}

#[test]
fn unknown_driver_type_is_unrecognized() {
    assert_eq!(driver_type_name(4), "unrecognized");
    assert_eq!(driver_type_name(0xffff), "unrecognized");
}

#[test]
fn feature_level_names_match_wine_debug_strings() {
    assert_eq!(feature_level_name(0xa000), "D3D10_FEATURE_LEVEL_10_0");
    assert_eq!(feature_level_name(0xa100), "D3D10_FEATURE_LEVEL_10_1");
    assert_eq!(feature_level_name(0x9100), "D3D10_FEATURE_LEVEL_9_1");
    assert_eq!(feature_level_name(0x9200), "D3D10_FEATURE_LEVEL_9_2");
    assert_eq!(feature_level_name(0x9300), "D3D10_FEATURE_LEVEL_9_3");
}

#[test]
fn unknown_feature_level_is_unrecognized() {
    assert_eq!(feature_level_name(0), "unrecognized");
    assert_eq!(feature_level_name(0xa200), "unrecognized");
}

#[test]
fn missing_device_output_is_invalid_argument() {
    let err = validate_device_args(false, 0xa000).expect_err("null device must be rejected");
    assert_eq!(err, CreateDeviceError::NullDeviceOutput);
    assert_eq!(err.hresult(), E_INVALIDARG);
}

#[test]
fn zero_feature_level_is_invalid_argument() {
    let err = validate_device_args(true, 0).expect_err("zero feature level must be rejected");
    assert_eq!(err, CreateDeviceError::ZeroFeatureLevel);
    assert_eq!(err.hresult(), E_INVALIDARG);
}

#[test]
fn device_check_takes_precedence_over_feature_level() {
    assert_eq!(
        validate_device_args(false, 0),
        Err(CreateDeviceError::NullDeviceOutput)
    );
}

#[test]
fn valid_device_arguments_pass_including_unknown_feature_level() {
    assert_eq!(validate_device_args(true, 0xa000), Ok(()));
    assert_eq!(validate_device_args(true, 0x1234), Ok(()));
}

#[test]
fn provided_adapter_ignores_driver_type() {
    assert_eq!(
        select_adapter_source(true, 0xdead, false),
        Ok(AdapterSource::Provided)
    );
}

#[test]
fn hardware_and_warp_enumerate_adapter_zero() {
    assert_eq!(
        select_adapter_source(false, 0, false),
        Ok(AdapterSource::EnumeratedHardware)
    );
    assert_eq!(
        select_adapter_source(false, 5, false),
        Ok(AdapterSource::EnumeratedHardware)
    );
}

#[test]
fn reference_and_null_use_reference_rasterizer() {
    assert_eq!(
        select_adapter_source(false, 1, false),
        Ok(AdapterSource::ReferenceRasterizer)
    );
    assert_eq!(
        select_adapter_source(false, 2, false),
        Ok(AdapterSource::ReferenceRasterizer)
    );
}

#[test]
fn software_driver_requires_swrast_module() {
    assert_eq!(
        select_adapter_source(false, 3, true),
        Ok(AdapterSource::SoftwareRasterizer)
    );
    let err = select_adapter_source(false, 3, false)
        .expect_err("software driver without swrast must fail");
    assert_eq!(err, CreateDeviceError::MissingSoftwareRasterizer);
    assert_eq!(err.hresult(), E_FAIL);
}

#[test]
fn unhandled_driver_type_fails_with_its_raw_value() {
    let err = select_adapter_source(false, 4, true).expect_err("driver 4 is not a D3D10 type");
    assert_eq!(err, CreateDeviceError::UnhandledDriverType(4));
    assert_eq!(err.hresult(), E_FAIL);
}

#[test]
fn error_messages_are_descriptive() {
    assert_eq!(
        CreateDeviceError::UnhandledDriverType(0x10).to_string(),
        "unhandled driver type 0x10"
    );
    assert_eq!(
        CreateDeviceError::NullDeviceOutput.to_string(),
        "device output pointer is null"
    );
    assert_eq!(
        CreateDeviceError::ZeroFeatureLevel.to_string(),
        "feature level is zero"
    );
    assert_eq!(
        CreateDeviceError::MissingSoftwareRasterizer.to_string(),
        "software driver requested without a swrast module"
    );
}
