//! Tests for the `atl80.spec` export table and the `atl80.manifest` / `Makefile.in` module data.
//!
//! The expectations are written out by hand from `dlls/atl80/atl80.spec`,
//! `dlls/atl80/atl80.manifest` and `dlls/atl80/Makefile.in`; none of them is read from disk.

use super::*;

const STUB_NAMES: [&str; 8] = [
    "AtlSetErrorInfo",
    "AtlDevModeW2A",
    "AtlWinModuleRegisterWndClassInfoW",
    "AtlWinModuleRegisterWndClassInfoA",
    "AtlUnRegisterTypeLib",
    "AtlWinModuleRegisterClassExW",
    "AtlWinModuleRegisterClassExA",
    "AtlWinModuleTerm",
];

#[test]
fn table_has_the_53_entries_of_the_spec_in_ordinal_order() {
    assert_eq!(ATL80_EXPORTS.len(), 53);
    assert_eq!(ATL80_EXPORTS[0].ordinal, 10);
    assert_eq!(ATL80_EXPORTS[0].name, "AtlAdvise");
    assert_eq!(ATL80_EXPORTS[52].ordinal, 66);
    assert_eq!(ATL80_EXPORTS[52].name, "AtlWinModuleTerm");
    for pair in ATL80_EXPORTS.windows(2) {
        assert!(pair[0].ordinal < pair[1].ordinal);
    }
}

#[test]
fn spec_leaves_ordinals_16_21_33_and_57_unassigned() {
    for ordinal in [1, 9, 16, 21, 33, 57, 67] {
        assert_eq!(atl80_export_by_ordinal(ordinal), None);
    }
}

#[test]
fn lookup_by_ordinal_and_name_agree() {
    for export in &ATL80_EXPORTS {
        assert_eq!(atl80_export_by_ordinal(export.ordinal), Some(export));
        assert_eq!(atl80_export_by_name(export.name), Some(export));
    }
    assert_eq!(atl80_export_by_name("NoSuchExport"), None);
    // Export names are case sensitive.
    assert_eq!(atl80_export_by_name("atlgetversion"), None);
}

#[test]
fn register_server_is_ordinal_18_with_three_arguments() {
    let export = atl80_export_by_name("AtlComModuleRegisterServer");
    assert_eq!(
        export,
        Some(&Export {
            ordinal: 18,
            name: "AtlComModuleRegisterServer",
            kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Long, ArgType::Ptr]),
        })
    );
    assert_eq!(export.and_then(|e| e.arg_count()), Some(3));
}

#[test]
fn argument_types_follow_the_spec() {
    let kind = |name: &str| atl80_export_by_name(name).map(|e| e.kind);
    assert_eq!(
        kind("AtlRegisterTypeLib"),
        Some(ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Wstr]))
    );
    assert_eq!(
        kind("AtlAxDialogBoxA"),
        Some(ExportKind::Stdcall(&[
            ArgType::Long,
            ArgType::Str,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Long
        ]))
    );
    assert_eq!(
        kind("AtlAxCreateControlLicEx"),
        Some(ExportKind::Stdcall(&[
            ArgType::Wstr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Wstr
        ]))
    );
    assert_eq!(kind("AtlAxWinInit"), Some(ExportKind::Stdcall(&[])));
}

#[test]
fn ordinals_of_selected_exports() {
    let ordinal = |name: &str| atl80_export_by_name(name).map(|e| e.ordinal);
    assert_eq!(ordinal("AtlUnadvise"), Some(11));
    assert_eq!(ordinal("AtlAxWinInit"), Some(42));
    assert_eq!(ordinal("AtlGetVersion"), Some(34));
    assert_eq!(ordinal("AtlRegisterClassCategoriesHelper"), Some(49));
    assert_eq!(ordinal("AtlModuleAddTermFunc"), Some(58));
    assert_eq!(ordinal("AtlWinModuleInit"), Some(65));
}

#[test]
fn exactly_eight_exports_are_stubs_and_they_match_the_stub_helpers() {
    let stubs: Vec<&str> = ATL80_EXPORTS
        .iter()
        .filter(|e| e.kind == ExportKind::Stub)
        .map(|e| e.name)
        .collect();
    assert_eq!(stubs, STUB_NAMES);
    for name in STUB_NAMES {
        let export = atl80_export_by_name(name);
        assert_eq!(export.and_then(|e| e.arg_count()), None);
    }
}

#[test]
fn stub_exception_for_export_names_the_export() {
    let ordinals = [25, 29, 45, 46, 55, 62, 63, 66];
    for (name, ordinal) in STUB_NAMES.iter().zip(ordinals) {
        let by_name = atl80_stub_exception_by_name(name);
        let by_ordinal = atl80_stub_exception_by_ordinal(ordinal);
        assert_eq!(by_name, by_ordinal);
        let record = by_name.expect("stub export");
        assert_eq!(record.module, "atl80.dll");
        assert_eq!(record.function, *name);
        assert_eq!(record.code, EXCEPTION_WINE_STUB);
        assert_eq!(record.flags, EXCEPTION_NONCONTINUABLE);
        assert_eq!(record.number_parameters, 2);
    }
    assert_eq!(
        atl80_stub_exception_by_name("AtlSetErrorInfo"),
        Ok(atl_set_error_info())
    );
    assert_eq!(
        atl80_stub_exception_by_ordinal(66),
        Ok(atl_win_module_term())
    );
}

#[test]
fn stub_exception_lookup_reports_typed_errors() {
    assert_eq!(
        atl80_stub_exception_by_name("AtlGetVersion"),
        Err(ExportError::NotAStub)
    );
    assert_eq!(
        atl80_stub_exception_by_ordinal(18),
        Err(ExportError::NotAStub)
    );
    assert_eq!(
        atl80_stub_exception_by_name("Nope"),
        Err(ExportError::NotFound)
    );
    assert_eq!(
        atl80_stub_exception_by_ordinal(16),
        Err(ExportError::NotFound)
    );
}

#[test]
fn module_data_comes_from_makefile_and_manifest() {
    let module = atl80_module_info();
    assert_eq!(module.name, "atl80.dll");
    assert_eq!(module.import_library, "atl80");
    assert_eq!(
        module.imports,
        ["oleaut32", "user32", "ole32", "gdi32", "advapi32", "uuid", "shlwapi"]
    );
    assert_eq!(module.parent_source_dir, "../atl");
    assert_eq!(
        module.sources,
        [
            "atl.c",
            "atl80.c",
            "atl80.rc",
            "atl_ax.c",
            "atl_lib.idl",
            "registrar.c"
        ]
    );
    assert_eq!(
        module.manifest,
        AssemblyIdentity {
            kind: "win32",
            name: "Microsoft.VC80.ATL",
            version: "8.0.50727.4053",
            processor_architecture: "",
            public_key_token: "1fc8b3b9a1e18e3b",
            file: "atl80.dll",
        }
    );
}

#[test]
fn test_dll_manifest_depends_on_the_vc80_atl_assembly() {
    let dependency = atl80_test_manifest_dependency();
    assert_eq!(dependency.name, "microsoft.vc80.atl");
    assert_eq!(dependency.version, "8.0.50727.42");
    assert_eq!(dependency.public_key_token, "1fc8b3b9a1e18e3b");
    assert_eq!(dependency.processor_architecture, "*");
}
