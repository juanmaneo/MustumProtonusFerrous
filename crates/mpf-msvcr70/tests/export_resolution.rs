use mpf_msvcr70::{resolve_export_target, EXPORT_TARGETS};

#[test]
fn public_resolver_maps_spec_aliases_to_their_implementations() {
    assert_eq!(resolve_export_target("putwc"), Some("fputwc"));
    assert_eq!(resolve_export_target("__p__iob"), Some("__iob_func"));
    assert_eq!(resolve_export_target("_stat"), Some("_stat32"));
    assert_eq!(resolve_export_target("_HUGE"), Some("MSVCRT__HUGE"));
    assert_eq!(
        resolve_export_target("_getdrives"),
        Some("kernel32.GetLogicalDrives")
    );
}

#[test]
fn resolver_only_returns_explicit_spec_targets() {
    assert_eq!(resolve_export_target("malloc"), None);
    assert_eq!(resolve_export_target("not_an_msvcr70_export"), None);
}

#[test]
fn public_table_has_unique_exports_and_matches_the_resolver() {
    assert_eq!(EXPORT_TARGETS.len(), 136);

    for (index, entry) in EXPORT_TARGETS.iter().enumerate() {
        assert!(!EXPORT_TARGETS[index + 1..]
            .iter()
            .any(|other| other.export == entry.export));
        assert_eq!(resolve_export_target(entry.export), Some(entry.target));
    }
}
