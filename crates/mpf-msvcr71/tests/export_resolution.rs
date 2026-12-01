use mpf_msvcr71::{resolve_export_target, EXPORT_TARGETS};

#[test]
fn wine_spec_aliases_resolve_to_their_implementation_targets() {
    assert_eq!(resolve_export_target("_fstat"), Some("_fstat32"));
    assert_eq!(resolve_export_target("__argc"), Some("MSVCRT___argc"));
    assert_eq!(
        resolve_export_target("__threadhandle"),
        Some("kernel32.GetCurrentThread")
    );
    assert_eq!(resolve_export_target("putwc"), Some("fputwc"));
    assert_eq!(
        resolve_export_target("??0bad_cast@@QAE@PBD@Z"),
        Some("bad_cast_ctor_charptr")
    );
}

#[test]
fn target_resolution_is_case_sensitive_and_only_applies_to_explicit_aliases() {
    assert_eq!(resolve_export_target("_FSTAT"), None);
    assert_eq!(resolve_export_target("malloc"), None);
    assert_eq!(resolve_export_target("not_an_export"), None);
}

#[test]
fn resolver_agrees_with_the_public_target_table() {
    for &(export, target) in EXPORT_TARGETS {
        assert_eq!(resolve_export_target(export), Some(target), "{export}");
    }
}
