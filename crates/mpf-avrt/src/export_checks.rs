//! Export-table checks seeded from `dlls/avrt/avrt.spec`.

use super::*;

#[test]
fn all_exports_have_unique_automatic_ordinals() {
    assert_eq!(EXPORTS.len(), 14);
    assert_eq!(
        EXPORTS
            .iter()
            .map(|entry| entry.ordinal)
            .collect::<Vec<_>>(),
        (1..=14).collect::<Vec<_>>()
    );
    for entry in EXPORTS {
        assert_eq!(export(entry.name), Some(entry));
        assert_eq!(export_by_ordinal(entry.ordinal), Some(entry));
        assert_eq!(export_ordinal(entry.name), Some(entry.ordinal));
    }
    assert_eq!(export("avsetmmthreadpriority"), None);
    assert_eq!(export_by_ordinal(0), None);
    assert_eq!(export_by_ordinal(15), None);
}

#[test]
fn signatures_and_private_import_policy_match_the_spec() {
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|entry| entry.kind == ExportKind::Stdcall)
            .count(),
        7
    );
    assert_eq!(
        EXPORTS
            .iter()
            .filter(|entry| entry.kind == ExportKind::Stub)
            .count(),
        7
    );
    assert!(EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stub)
        .all(|entry| entry.private && entry.args.is_empty()));
    assert!(EXPORTS
        .iter()
        .filter(|entry| entry.kind == ExportKind::Stdcall)
        .all(|entry| !entry.private));
    assert_eq!(
        EXPORTS[0]
            .args
            .iter()
            .map(|arg| arg.stack_bytes_i386())
            .sum::<u32>(),
        8
    );
    assert_eq!(
        EXPORTS[9]
            .args
            .iter()
            .map(|arg| arg.stack_bytes_i386())
            .sum::<u32>(),
        12
    );
    assert_eq!(import_ordinal("AvQuerySystemResponsiveness"), Some(1));
    assert_eq!(import_ordinal("AvRtCreateThreadOrderingGroup"), None);
}

#[test]
fn default_dll_main_matches_wine_crt() {
    for reason in [0, DLL_PROCESS_ATTACH, 2, 3, u32::MAX] {
        assert_eq!(
            dll_main(reason),
            DllMainOutcome {
                ret: true,
                disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
            }
        );
    }
}
