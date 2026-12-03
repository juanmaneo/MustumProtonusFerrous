//! Derived from Wine's `dlls/faultrep/tests/faultrep.c` `test_AddERExcludedApplicationA`.

use mpf_faultrep::{
    excluded_application_value_name_a, ERROR_INVALID_PARAMETER, ERROR_NO_UNICODE_TRANSLATION,
};

fn w(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn null_name_fails() {
    assert_eq!(
        excluded_application_value_name_a(None),
        Err(ERROR_INVALID_PARAMETER),
        "a null name must fail"
    );
}

#[test]
fn empty_name_fails() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"")),
        Err(ERROR_INVALID_PARAMETER),
        "an empty name must fail"
    );
}

#[test]
fn plain_name_is_registered() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"winetest_faultrep.exe")),
        Ok(w("winetest_faultrep.exe")),
        "a plain name must reach the wide entry point unchanged"
    );
}

#[test]
fn repeated_add_gives_same_result() {
    let first = excluded_application_value_name_a(Some(b"winetest_faultrep.exe"));
    let second = excluded_application_value_name_a(Some(b"winetest_faultrep.exe"));
    assert_eq!(
        first, second,
        "adding an already present name must succeed again"
    );
}

#[test]
fn path_keeps_last_component() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"C:\\Games\\Foo\\game.exe")),
        Ok(w("game.exe")),
        "only the text after the last backslash is registered"
    );
}

#[test]
fn trailing_backslash_fails() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"C:\\Games\\Foo\\")),
        Err(ERROR_INVALID_PARAMETER),
        "nothing after the last backslash must fail"
    );
}

#[test]
fn name_is_cut_at_nul() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"game.exe\0junk")),
        Ok(w("game.exe")),
        "bytes after the first NUL are ignored"
    );
}

#[test]
fn non_ascii_directory_is_not_part_of_value_name() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"C:\\\xe9\\game.exe")),
        Ok(w("game.exe")),
        "a non-ASCII directory must not fail, as Wine registers only the basename"
    );
}

#[test]
fn non_ascii_directory_with_trailing_backslash_is_invalid_parameter() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"C:\\\xe9\\")),
        Err(ERROR_INVALID_PARAMETER),
        "an empty basename must fail with invalid parameter"
    );
}

#[test]
fn non_ascii_name_is_not_modelled() {
    assert_eq!(
        excluded_application_value_name_a(Some(b"\xe9.exe")),
        Err(ERROR_NO_UNICODE_TRANSLATION),
        "the host code page is not modelled, so non-ASCII must be rejected"
    );
}
