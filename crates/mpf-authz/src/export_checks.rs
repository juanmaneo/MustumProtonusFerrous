//! Export-table and ordinal-dispatch checks seeded from `dlls/authz/authz.spec`.

use super::*;

#[test]
fn spec_metadata_covers_all_automatic_ordinals_once() {
    assert_eq!(AUTHZ_EXPORTS.len(), 42);
    assert_eq!(
        AUTHZ_EXPORTS
            .iter()
            .map(|entry| entry.ordinal)
            .collect::<Vec<_>>(),
        (1..=42).collect::<Vec<_>>()
    );
    assert_eq!(
        AUTHZ_EXPORTS
            .iter()
            .filter(|entry| entry.kind == ExportKind::Stdcall)
            .count(),
        AUTHZ_SPEC_STDCALL_EXPORTS.len()
    );
    assert_eq!(
        AUTHZ_EXPORTS
            .iter()
            .filter(|entry| entry.kind == ExportKind::Stub)
            .count(),
        AUTHZ_SPEC_STUB_EXPORTS.len()
    );
    for export in AUTHZ_EXPORTS {
        assert_eq!(authz_export_ordinal(export.name), Some(export.ordinal));
        assert_eq!(authz_export_by_ordinal(export.ordinal), Some(export));
        assert!(
            authz_spec_export(export.name).is_some(),
            "{} should be declared by the spec",
            export.name
        );
    }
}

#[test]
fn stdcall_signatures_and_import_visibility_match_the_spec() {
    let stdcalls = AUTHZ_EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stdcall)
        .collect::<Vec<_>>();
    assert_eq!(
        stdcalls.iter().map(|entry| entry.name).collect::<Vec<_>>(),
        AUTHZ_SPEC_STDCALL_EXPORTS
            .iter()
            .map(|entry| entry.name)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        stdcalls.iter().map(|entry| entry.args).collect::<Vec<_>>(),
        AUTHZ_SPEC_STDCALL_EXPORTS
            .iter()
            .map(|entry| entry.args)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        stdcalls
            .iter()
            .map(|entry| entry.private)
            .collect::<Vec<_>>(),
        vec![false; 7]
    );
    assert!(AUTHZ_EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stub)
        .all(|entry| entry.private && entry.args.is_empty()));
    assert_eq!(authz_import_ordinal("AuthzAccessCheck"), Some(1));
    assert_eq!(authz_import_ordinal("AuthzAddSidsToContext"), None);
}

#[test]
fn ordinal_dispatch_matches_name_dispatch_and_rejects_unknown_ordinals() {
    for export in AUTHZ_EXPORTS {
        let mut by_name_error = 5;
        let by_name = authz_export_call(export.name, &mut by_name_error).unwrap();
        let mut by_ordinal_error = 5;
        let by_ordinal = authz_export_call_ordinal(export.ordinal, &mut by_ordinal_error).unwrap();
        assert_eq!(by_name, by_ordinal, "{}", export.name);
        assert_eq!(by_name_error, by_ordinal_error, "{}", export.name);
    }
    assert_eq!(
        authz_export_call_ordinal(0, &mut 5),
        Err(AuthzError::UnknownOrdinal { ordinal: 0 })
    );
    assert_eq!(
        authz_export_call_ordinal(43, &mut 5),
        Err(AuthzError::UnknownOrdinal { ordinal: 43 })
    );
}
