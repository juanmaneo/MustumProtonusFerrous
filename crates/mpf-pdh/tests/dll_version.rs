use mpf_pdh::{get_dll_version, ERROR_SUCCESS, PDH_INVALID_ARGUMENT, PDH_VERSION};

// Derived from Wine's dlls/pdh/tests/pdh.c:test_PdhGetDllVersion.
#[test]
fn get_dll_version_matches_wine_behavior() {
    assert_eq!(get_dll_version(None), PDH_INVALID_ARGUMENT);

    let mut version = u32::MAX;
    assert_eq!(get_dll_version(Some(&mut version)), ERROR_SUCCESS);
    assert_eq!(version, PDH_VERSION);
}
