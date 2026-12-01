use mpf_msvcr90::{resolve_export_target, EXPORT_TARGETS};

#[test]
fn resolves_wine_spec_function_aliases() {
    assert_eq!(resolve_export_target("_malloc_crt"), Some("malloc"));
    assert_eq!(
        resolve_export_target("__CxxFrameHandler3"),
        Some("__CxxFrameHandler")
    );
    assert_eq!(
        resolve_export_target("??1exception@std@@UEAA@XZ"),
        Some("exception_dtor")
    );
}

#[test]
fn resolves_wine_spec_data_forwarders_and_rejects_unknown_exports() {
    assert_eq!(resolve_export_target("_HUGE"), Some("MSVCRT__HUGE"));
    assert_eq!(resolve_export_target("not_an_msvcr90_export"), None);
}

#[test]
fn exposes_the_crate_local_export_target_table() {
    assert!(EXPORT_TARGETS.iter().any(|mapping| {
        mapping.export == "_getdrives" && mapping.target == "kernel32.GetLogicalDrives"
    }));
}
