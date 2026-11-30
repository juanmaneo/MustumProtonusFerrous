//! Additional checks around the Wine-sourced surface and boundary cases.

use super::*;

#[test]
fn export_count_and_gaps_are_pinned() {
    assert_eq!(EXPORTS.len(), 51);
    assert_eq!(EXPORTS.first(), Some(&(4, "IMMGETDEFAULTIMEWND")));
    assert_eq!(EXPORTS.last(), Some(&(180, "IMMSYNCCONVERSION")));
    for missing in [15, 160, 161] {
        assert!(!EXPORTS.iter().any(|&(ordinal, _)| ordinal == missing));
    }
}

#[test]
fn general_stub_helper_preserves_empty_and_arbitrary_names() {
    let empty = wine_spec_unimplemented_stub("", "");
    assert_eq!(empty.module, "");
    assert_eq!(empty.function, "");

    let arbitrary = wine_spec_unimplemented_stub("custom.dll", "CustomEntry");
    assert_eq!(arbitrary.module, "custom.dll");
    assert_eq!(arbitrary.function, "CustomEntry");
    assert_eq!(arbitrary.code, EXCEPTION_WINE_STUB);
    assert_eq!(arbitrary.flags, EXCEPTION_NONCONTINUABLE);
    assert_eq!(arbitrary.number_parameters, 2);
}
