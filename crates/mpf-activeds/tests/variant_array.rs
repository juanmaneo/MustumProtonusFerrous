//! `ADsBuildVarArrayStr` from `dlls/activeds/activeds_main.c` with NULL BSTR elements.

use mpf_activeds::variant_array::{build_var_array_str, try_build_var_array_str, AdsVariant};
use mpf_activeds::ValueError;

#[test]
fn empty_input_builds_an_empty_array() {
    assert_eq!(try_build_var_array_str(&[]), Ok(Vec::new()));
}

#[test]
fn non_null_elements_build_bstr_items_in_order() {
    assert_eq!(
        try_build_var_array_str(&[Some("prop1"), Some("")]),
        Ok(vec![
            AdsVariant::BStr("prop1".to_owned()),
            AdsVariant::BStr(String::new()),
        ])
    );
}

#[test]
fn a_null_element_fails_the_whole_array_with_out_of_memory() {
    // `SysAllocString(NULL)` returns NULL, which `ADsBuildVarArrayStr` reports as E_OUTOFMEMORY.
    assert_eq!(
        try_build_var_array_str(&[Some("prop1"), None, Some("prop2")]),
        Err(ValueError::OutOfMemory)
    );
    assert_eq!(
        try_build_var_array_str(&[None]),
        Err(ValueError::OutOfMemory)
    );
}

#[test]
fn sysallocstring_truncates_elements_at_nul() {
    let expected = vec![
        AdsVariant::BStr("prop".to_owned()),
        AdsVariant::BStr(String::new()),
    ];
    assert_eq!(
        try_build_var_array_str(&[Some("prop\0ignored"), Some("\0ignored")]),
        Ok(expected.clone())
    );
    assert_eq!(
        build_var_array_str(&["prop\0ignored", "\0ignored"]),
        expected
    );
}
