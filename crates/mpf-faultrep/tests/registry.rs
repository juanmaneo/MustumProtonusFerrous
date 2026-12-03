use mpf_advapi32::{RegValue, Registry, RootKey};
use mpf_faultrep::{
    add_excluded_application_a, add_excluded_application_w, ExclusionError,
    ERROR_NO_UNICODE_TRANSLATION, EXCLUSION_LIST_KEY,
};

#[test]
fn writes_basename_as_dword() {
    let mut registry = Registry::new();
    let name: Vec<u16> = "C:\\Games\\game.exe".encode_utf16().collect();
    add_excluded_application_w(&mut registry, Some(&name)).expect("registration should succeed");
    let key = registry
        .reg_open_key_ex_w(RootKey::LocalMachine, EXCLUSION_LIST_KEY)
        .expect("exclusion key should exist");
    assert_eq!(
        registry.reg_query_value_ex_w(key, "game.exe"),
        Ok(RegValue::Dword(1)),
        "basename should contain DWORD 1"
    );
}

#[test]
fn rejects_invalid_name_without_creating_key() {
    let mut registry = Registry::new();
    assert!(
        matches!(
            add_excluded_application_w(&mut registry, Some(&[])),
            Err(ExclusionError::InvalidName(_))
        ),
        "empty name should fail"
    );
    assert!(
        registry.hives.is_empty(),
        "invalid name must not create the key"
    );
}

#[test]
fn rejects_unpaired_surrogate_without_creating_key() {
    let mut registry = Registry::new();
    assert!(
        matches!(
            add_excluded_application_w(&mut registry, Some(&[0xd800])),
            Err(ExclusionError::InvalidUtf16(_))
        ),
        "unrepresentable name should fail"
    );
    assert!(
        registry.hives.is_empty(),
        "unrepresentable name must not create the key"
    );
}

#[test]
fn repeated_registration_replaces_value() {
    let mut registry = Registry::new();
    let name: Vec<u16> = "app.exe".encode_utf16().collect();
    add_excluded_application_w(&mut registry, Some(&name))
        .expect("first registration should succeed");
    let key = registry
        .reg_open_key_ex_w(RootKey::LocalMachine, EXCLUSION_LIST_KEY)
        .expect("exclusion key should exist");
    assert_eq!(
        registry.reg_set_value_ex_w(key, "app.exe", RegValue::Dword(42)),
        0,
        "existing value should be changed"
    );
    add_excluded_application_w(&mut registry, Some(&name))
        .expect("repeated registration should succeed");
    assert_eq!(
        registry.reg_query_value_ex_w(key, "app.exe"),
        Ok(RegValue::Dword(1)),
        "registration should replace the value"
    );
}

#[test]
fn ansi_path_writes_basename_as_dword() {
    let mut registry = Registry::new();
    add_excluded_application_a(&mut registry, Some(b"C:\\Games\\game.exe"))
        .expect("ANSI registration should succeed");
    let key = registry
        .reg_open_key_ex_w(RootKey::LocalMachine, EXCLUSION_LIST_KEY)
        .expect("exclusion key should exist");
    assert_eq!(
        registry.reg_query_value_ex_w(key, "game.exe"),
        Ok(RegValue::Dword(1)),
        "ANSI basename should contain DWORD 1"
    );
}

#[test]
fn ansi_non_ascii_directory_writes_basename_as_dword() {
    let mut registry = Registry::new();
    add_excluded_application_a(&mut registry, Some(b"C:\\\xe9\\game.exe"))
        .expect("non-ASCII directory should not block registration");
    let key = registry
        .reg_open_key_ex_w(RootKey::LocalMachine, EXCLUSION_LIST_KEY)
        .expect("exclusion key should exist");
    assert_eq!(
        registry.reg_query_value_ex_w(key, "game.exe"),
        Ok(RegValue::Dword(1)),
        "basename should contain DWORD 1"
    );
}

#[test]
fn ansi_non_ascii_name_is_rejected_without_creating_key() {
    let mut registry = Registry::new();
    assert_eq!(
        add_excluded_application_a(&mut registry, Some(b"\xe9.exe")).map_err(|err| match err {
            ExclusionError::InvalidName(code) => code,
            other => panic!("expected InvalidName, got {other:?}"),
        }),
        Err(ERROR_NO_UNICODE_TRANSLATION),
        "non-ASCII ANSI name should fail with no unicode translation"
    );
    assert!(
        registry.hives.is_empty(),
        "invalid name must not create the key"
    );
}
