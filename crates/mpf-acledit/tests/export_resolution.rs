use mpf_acledit::{resolve_export_target, ExportTarget, SpecKind, SPEC_ENTRIES};

#[test]
fn resolves_callable_and_stub_exports_from_wine_spec() {
    assert_eq!(
        resolve_export_target("FMExtensionProcW"),
        Some(ExportTarget::Local),
        "FMExtensionProcW should resolve to the implemented entry point"
    );

    for name in [
        "EditAuditInfo",
        "EditOwnerInfo",
        "EditPermissionInfo",
        "SedDiscretionaryAclEditor",
        "SedSystemAclEditor",
        "SedTakeOwnership",
    ] {
        assert_eq!(
            resolve_export_target(name),
            Some(ExportTarget::Stub),
            "declared stub export {name} should resolve as a stub"
        );
    }
}

#[test]
fn export_resolution_agrees_with_the_spec_table() {
    for entry in SPEC_ENTRIES {
        let expected = match (entry.private, entry.kind) {
            (true, _) => None,
            (false, SpecKind::Stub) => Some(ExportTarget::Stub),
            (false, SpecKind::Stdcall { .. }) => Some(ExportTarget::Local),
        };
        assert_eq!(
            resolve_export_target(entry.name),
            expected,
            "{}",
            entry.name
        );
    }
}

#[test]
fn unknown_and_case_mismatched_export_names_do_not_resolve() {
    assert_eq!(
        resolve_export_target("not_an_acledit_export"),
        None,
        "an undeclared export should remain unresolved"
    );
    assert_eq!(
        resolve_export_target("fmextensionprocw"),
        None,
        "export names should match Wine's spec casing exactly"
    );
    assert_eq!(
        resolve_export_target("DllMain"),
        None,
        "the private DllMain entry should not be exposed as a public export"
    );
}
