//! Argument checks and input dispatch of `dlls/d3dx9_36/d3dx10_compiler.c`, as compiled into
//! `d3dx10_40`. Expectations are seeded from `dlls/d3dx10_43/tests/d3dx10.c`
//! (`test_create_effect_from_memory`, `test_create_effect_from_file`,
//! `test_create_effect_from_resource`, `test_preprocess_shader`).

use mpf_d3dx10_40::{
    effect_input_from_file, effect_input_from_memory, effect_input_from_resource, preprocess_input,
    EffectError, EffectInput, FileLoadError,
};

const S_OK: i32 = 0;
const E_FAIL: i32 = 0x8000_4005_u32 as i32;
const E_OUTOFMEMORY: i32 = 0x8007_000E_u32 as i32;
const D3DERR_INVALIDCALL: i32 = 0x8876_086C_u32 as i32;
const D3D10_ERROR_FILE_NOT_FOUND: i32 = 0x8879_0002_u32 as i32;
const D3DX10_ERR_INVALID_DATA: i32 = 0x8876_0B59_u32 as i32;

const COMPILED: &[u8] = b"DXBC\x01\x02\x03\x04";
const SOURCE: &[u8] = b"float4 main() : SV_Target { return 1.0; }\0";

fn hresult_of<T>(result: Result<T, EffectError>) -> i32 {
    match result {
        Ok(_) => S_OK,
        Err(error) => error.hresult(),
    }
}

#[test]
fn memory_null_data_and_null_device_fail_with_e_fail() {
    // test_create_effect_from_memory: "Test NULL data." and "Test NULL device."
    assert_eq!(
        effect_input_from_memory(None, true, None),
        Err(EffectError::NullData)
    );
    assert_eq!(
        hresult_of(effect_input_from_memory(None, true, None)),
        E_FAIL
    );

    assert_eq!(
        effect_input_from_memory(Some(SOURCE), false, Some("fx_4_0")),
        Err(EffectError::NullDevice)
    );
    assert_eq!(
        hresult_of(effect_input_from_memory(
            Some(SOURCE),
            false,
            Some("fx_4_0")
        )),
        E_FAIL
    );
}

#[test]
fn memory_null_device_is_checked_before_the_profile() {
    // Wine rejects a NULL device with E_FAIL before it looks at the profile.
    assert_eq!(
        effect_input_from_memory(Some(SOURCE), false, None),
        Err(EffectError::NullDevice)
    );
}

#[test]
fn memory_compiled_effect_is_passed_through_without_profile() {
    // test_create_effect_from_memory: "Test creating effect from compiled shader."
    assert_eq!(
        effect_input_from_memory(Some(COMPILED), true, None),
        Ok(EffectInput::Compiled(COMPILED))
    );
    assert_eq!(
        effect_input_from_memory(Some(COMPILED), true, Some("fx_4_0")),
        Ok(EffectInput::Compiled(COMPILED))
    );
}

#[test]
fn memory_source_without_profile_is_invalid_call() {
    // test_create_effect_from_memory: "Test creating effect from source without setting profile."
    assert_eq!(
        effect_input_from_memory(Some(SOURCE), true, None),
        Err(EffectError::ProfileRequired)
    );
    assert_eq!(
        hresult_of(effect_input_from_memory(Some(SOURCE), true, None)),
        D3DERR_INVALIDCALL
    );
}

#[test]
fn memory_source_with_profile_is_compiled_with_that_profile() {
    // test_create_effect_from_memory: "Test creating effect from source." (profile "fx_4_0")
    assert_eq!(
        effect_input_from_memory(Some(SOURCE), true, Some("fx_4_0")),
        Ok(EffectInput::Source {
            code: SOURCE,
            profile: "fx_4_0",
        })
    );
}

#[test]
fn memory_short_or_mismatched_magic_is_treated_as_source() {
    // The C checks `datasize < 4 || memcmp(dxbc, data, 4)`, so shorter data is source.
    assert_eq!(
        effect_input_from_memory(Some(b"DXB"), true, None),
        Err(EffectError::ProfileRequired)
    );
    assert_eq!(
        effect_input_from_memory(Some(&[]), true, None),
        Err(EffectError::ProfileRequired)
    );
    assert_eq!(
        effect_input_from_memory(Some(b"DXBD"), true, None),
        Err(EffectError::ProfileRequired)
    );
}

#[test]
fn file_null_name_fails_without_loading() {
    // test_create_effect_from_file: "Test NULL file name." (W and A variants).
    let mut loaded = false;
    let result = effect_input_from_file(None, true, None, &mut || {
        loaded = true;
        Ok(COMPILED)
    });
    assert_eq!(result, Err(EffectError::NullFileName));
    assert_eq!(hresult_of(result), E_FAIL);
    assert!(!loaded);
}

#[test]
fn file_missing_is_reported_as_file_not_found() {
    // test_create_effect_from_file: "Test non-existent file."
    let result = effect_input_from_file(Some("deadbeef"), true, None, &mut || {
        Err(FileLoadError::NotFound)
    });
    assert_eq!(result, Err(EffectError::FileNotFound));
    assert_eq!(hresult_of(result), D3D10_ERROR_FILE_NOT_FOUND);
}

#[test]
fn file_load_errors_other_than_missing_are_passed_through() {
    let out_of_memory = effect_input_from_file(Some("test.fx"), true, None, &mut || {
        Err(FileLoadError::OutOfMemory)
    });
    assert_eq!(hresult_of(out_of_memory), E_OUTOFMEMORY);

    let read_failed = effect_input_from_file(Some("test.fx"), true, None, &mut || {
        Err(FileLoadError::ReadFailed)
    });
    assert_eq!(hresult_of(read_failed), E_FAIL);
}

#[test]
fn file_compiled_effect_is_created_from_loaded_bytes() {
    // test_create_effect_from_file: "Test creating effect from compiled shader file."
    assert_eq!(
        effect_input_from_file(Some("test.fx"), true, None, &mut || Ok(COMPILED)),
        Ok(EffectInput::Compiled(COMPILED))
    );
}

#[test]
fn file_source_needs_profile_like_memory() {
    // test_create_effect_from_file: "Test creating effect from source file." (profile "fx_4_0")
    assert_eq!(
        effect_input_from_file(Some("test.fx"), true, None, &mut || Ok(SOURCE)),
        Err(EffectError::ProfileRequired)
    );
    assert_eq!(
        effect_input_from_file(Some("test.fx"), true, Some("fx_4_0"), &mut || Ok(SOURCE)),
        Ok(EffectInput::Source {
            code: SOURCE,
            profile: "fx_4_0",
        })
    );
}

#[test]
fn file_is_loaded_before_the_device_is_checked() {
    // Wine calls d3dx_load_file before create_effect, so a missing file wins over a NULL device.
    let result = effect_input_from_file(Some("deadbeef"), false, None, &mut || {
        Err(FileLoadError::NotFound)
    });
    assert_eq!(result, Err(EffectError::FileNotFound));

    let result = effect_input_from_file(Some("test.fx"), false, None, &mut || Ok(COMPILED));
    assert_eq!(result, Err(EffectError::NullDevice));
}

#[test]
fn resource_not_found_or_empty_is_invalid_data() {
    // test_create_effect_from_resource: NULL module, NULL resource name and non-existent name
    // all fail with D3DX10_ERR_INVALID_DATA before the device is used.
    assert_eq!(
        effect_input_from_resource(None, true, None),
        Err(EffectError::InvalidData)
    );
    assert_eq!(
        hresult_of(effect_input_from_resource(None, false, None)),
        D3DX10_ERR_INVALID_DATA
    );
    // A zero-size resource is rejected by d3dx_load_resource.
    assert_eq!(
        effect_input_from_resource(Some(&[]), true, Some("fx_4_0")),
        Err(EffectError::InvalidData)
    );
}

#[test]
fn resource_compiled_effect_is_created_from_located_bytes() {
    // test_create_effect_from_resource: "Test creating effect from compiled shader resource."
    assert_eq!(
        effect_input_from_resource(Some(COMPILED), true, None),
        Ok(EffectInput::Compiled(COMPILED))
    );
    assert_eq!(
        effect_input_from_resource(Some(SOURCE), true, Some("fx_4_0")),
        Ok(EffectInput::Source {
            code: SOURCE,
            profile: "fx_4_0",
        })
    );
}

#[test]
fn resource_device_and_profile_checks_follow_memory_rules() {
    assert_eq!(
        effect_input_from_resource(Some(COMPILED), false, None),
        Err(EffectError::NullDevice)
    );
    assert_eq!(
        effect_input_from_resource(Some(SOURCE), true, None),
        Err(EffectError::ProfileRequired)
    );
}

#[test]
fn preprocess_null_data_fails_with_e_fail() {
    // test_preprocess_shader: "hr = D3DX10PreprocessShaderFromMemory(NULL, 0, ...)" gives E_FAIL.
    assert_eq!(preprocess_input(None), Err(EffectError::NullData));
    assert_eq!(hresult_of(preprocess_input(None)), E_FAIL);
}

#[test]
fn preprocess_non_null_data_is_forwarded() {
    // test_preprocess_shader: the shader source is passed on to the preprocessor.
    assert_eq!(preprocess_input(Some(SOURCE)), Ok(SOURCE));
    assert_eq!(preprocess_input(Some(&[])), Ok(&[][..]));
}

#[test]
fn error_hresults_match_wine_headers() {
    // winerror.h: E_FAIL, E_OUTOFMEMORY, D3D10_ERROR_FILE_NOT_FOUND;
    // d3d8.h/d3d9.h: D3DERR_INVALIDCALL; d3dx10.h: D3DX10_ERR_INVALID_DATA = MAKE_DDHRESULT(2905).
    let cases = [
        (EffectError::NullData, E_FAIL),
        (EffectError::NullDevice, E_FAIL),
        (EffectError::NullFileName, E_FAIL),
        (EffectError::ReadFailed, E_FAIL),
        (EffectError::OutOfMemory, E_OUTOFMEMORY),
        (EffectError::ProfileRequired, D3DERR_INVALIDCALL),
        (EffectError::FileNotFound, D3D10_ERROR_FILE_NOT_FOUND),
        (EffectError::InvalidData, D3DX10_ERR_INVALID_DATA),
    ];
    for (error, expected) in cases {
        assert_eq!(error.hresult(), expected, "{error:?}");
    }
}
