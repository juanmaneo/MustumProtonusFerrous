use mpf_twain_32::{resolve_export, ForwardedExport};

#[test]
fn dsm_entry_resolves_to_the_source_manager_forwarder() {
    assert_eq!(
        resolve_export("DSM_Entry"),
        Some(&ForwardedExport {
            name: "DSM_Entry",
            target_module: "twaindsm",
            target_name: "DSM_Entry",
        })
    );
}

#[test]
fn undeclared_export_does_not_resolve() {
    assert_eq!(resolve_export("Unknown_Entry"), None);
}
