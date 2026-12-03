//! Public-API tests for the `acledit.spec` export table.
//!
//! Expectations come from `dlls/acledit/acledit.spec`:
//!
//! ```text
//! 1 stub EditAuditInfo
//! 2 stub EditOwnerInfo
//! 3 stub EditPermissionInfo
//! 4 stdcall FMExtensionProcW(long long long)
//! 5 stdcall -private DllMain(long long ptr)
//! 6 stub SedDiscretionaryAclEditor
//! 7 stub SedSystemAclEditor
//! 8 stub SedTakeOwnership
//! ```

use mpf_acledit::{
    call_export_by_ordinal, export_ordinal, spec_entry_by_name, spec_entry_by_ordinal, ExportCall,
    SpecError, SpecKind, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, MODULE_FILE_NAME,
    SPEC_ENTRIES,
};

#[test]
fn spec_table_lists_all_eight_entries_in_ordinal_order() {
    let expected: [(u16, &str); 8] = [
        (1, "EditAuditInfo"),
        (2, "EditOwnerInfo"),
        (3, "EditPermissionInfo"),
        (4, "FMExtensionProcW"),
        (5, "DllMain"),
        (6, "SedDiscretionaryAclEditor"),
        (7, "SedSystemAclEditor"),
        (8, "SedTakeOwnership"),
    ];
    assert_eq!(SPEC_ENTRIES.len(), expected.len());
    for (entry, (ordinal, name)) in SPEC_ENTRIES.iter().zip(expected) {
        assert_eq!(entry.ordinal, ordinal);
        assert_eq!(entry.name, name);
    }
}

#[test]
fn spec_entry_kinds_and_privacy_follow_the_spec() {
    for ordinal in [1, 2, 3, 6, 7, 8] {
        let entry = spec_entry_by_ordinal(ordinal).expect("declared ordinal");
        assert_eq!(entry.kind, SpecKind::Stub);
        assert!(!entry.private);
        assert_eq!(entry.stdcall_arg_bytes(), None);
    }

    let fm = spec_entry_by_ordinal(4).expect("ordinal 4");
    assert_eq!(fm.kind, SpecKind::Stdcall { arg_count: 3 });
    assert!(!fm.private);
    // Three `long` arguments, 4 bytes each.
    assert_eq!(fm.stdcall_arg_bytes(), Some(12));

    let dll_main = spec_entry_by_ordinal(5).expect("ordinal 5");
    assert_eq!(dll_main.kind, SpecKind::Stdcall { arg_count: 3 });
    assert!(dll_main.private);
    assert_eq!(dll_main.stdcall_arg_bytes(), Some(12));
}

#[test]
fn lookup_by_name_includes_private_entries_and_is_case_sensitive() {
    assert_eq!(
        spec_entry_by_name("DllMain").map(|e| e.ordinal),
        Ok(5),
        "private DllMain is still in the spec table"
    );
    assert_eq!(
        spec_entry_by_name("FMExtensionProcW").map(|e| e.ordinal),
        Ok(4)
    );
    assert_eq!(
        spec_entry_by_name("fmextensionprocw"),
        Err(SpecError::UnknownName)
    );
    assert_eq!(spec_entry_by_name(""), Err(SpecError::UnknownName));
}

#[test]
fn lookup_by_unknown_ordinal_is_a_typed_error() {
    for ordinal in [0, 9, 100, u16::MAX] {
        assert_eq!(
            spec_entry_by_ordinal(ordinal),
            Err(SpecError::UnknownOrdinal(ordinal))
        );
    }
}

#[test]
fn export_ordinal_resolves_public_names_only() {
    assert_eq!(export_ordinal("EditAuditInfo"), Ok(1));
    assert_eq!(export_ordinal("FMExtensionProcW"), Ok(4));
    assert_eq!(export_ordinal("SedTakeOwnership"), Ok(8));
    assert_eq!(export_ordinal("DllMain"), Err(SpecError::PrivateExport));
    assert_eq!(export_ordinal("nope"), Err(SpecError::UnknownName));
}

#[test]
fn calling_ordinal_4_runs_fm_extension_proc_w() {
    assert_eq!(
        call_export_by_ordinal(4, 0x1234, 0x400, -1),
        Ok(ExportCall::Returned(0))
    );
    assert_eq!(
        call_export_by_ordinal(4, usize::MAX, usize::MAX, isize::MIN),
        Ok(ExportCall::Returned(0))
    );
}

#[test]
fn calling_a_stub_ordinal_raises_the_wine_stub_exception() {
    match call_export_by_ordinal(7, 0, 0, 0) {
        Ok(ExportCall::Raised(e)) => {
            assert_eq!(e.code, EXCEPTION_WINE_STUB);
            assert_eq!(e.flags, EXCEPTION_NONCONTINUABLE);
            assert_eq!(e.module, MODULE_FILE_NAME);
            assert_eq!(e.function, "SedSystemAclEditor");
        }
        other => panic!("expected stub exception, got {other:?}"),
    }
}

#[test]
fn spec_errors_have_stable_messages() {
    assert_eq!(
        SpecError::UnknownOrdinal(9).to_string(),
        "no acledit.spec entry with ordinal 9"
    );
    assert_eq!(
        SpecError::UnknownName.to_string(),
        "no acledit.spec entry with this name"
    );
    assert_eq!(
        SpecError::PrivateExport.to_string(),
        "acledit.spec entry is private"
    );
}

#[test]
fn calling_private_dll_main_or_unknown_ordinals_is_rejected() {
    assert_eq!(
        call_export_by_ordinal(5, 0, 0, 0),
        Err(SpecError::PrivateExport)
    );
    assert_eq!(
        call_export_by_ordinal(9, 0, 0, 0),
        Err(SpecError::UnknownOrdinal(9))
    );
}
