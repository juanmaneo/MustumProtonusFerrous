use mpf_t2embed::{
    embedding_enabled_for_outline_face_name, RegistryValue, E_ERRORACCESSINGFACENAME,
};
use std::ffi::CString;

#[test]
fn outline_metrics_face_name_drives_embedding_lookup() {
    let disabled = [RegistryValue {
        name: b"Tahoma",
        dword: Some(0),
    }];
    let face_name = CString::new("Tahoma").unwrap();

    assert_eq!(
        embedding_enabled_for_outline_face_name(Some(&face_name), &disabled),
        Ok(false)
    );
}

#[test]
fn failed_outline_metrics_read_returns_wine_error() {
    assert_eq!(
        embedding_enabled_for_outline_face_name(None, &[]),
        Err(E_ERRORACCESSINGFACENAME)
    );
}

#[test]
fn successful_metrics_with_no_matching_registry_value_defaults_to_enabled() {
    let face_name = CString::new("Tahoma").unwrap();

    assert_eq!(
        embedding_enabled_for_outline_face_name(Some(&face_name), &[]),
        Ok(true)
    );
}
