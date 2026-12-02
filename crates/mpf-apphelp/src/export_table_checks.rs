//! Tests for the export table taken from `dlls/apphelp/apphelp.spec` and
//! `dlls/apphelp/Makefile.in`, through the public API only.

use crate::{
    export_kind, ExportKind, SpecArg, IMPLEMENTED_EXPORTS, MODULE_NAME, PREFER_NATIVE,
    STUB_EXPORTS, TOTAL_EXPORTS,
};
use SpecArg::{Long, Ptr, Str, Wstr};

#[test]
// The constant is the point of the check: it pins the Makefile value.
#[allow(clippy::assertions_on_constants, clippy::bool_assert_comparison)]
fn module_metadata_comes_from_makefile_in() {
    assert_eq!(MODULE_NAME, "apphelp.dll");
    assert!(PREFER_NATIVE);
}

#[test]
fn spec_has_168_exports_13_implemented_and_155_stubs() {
    assert_eq!(IMPLEMENTED_EXPORTS.len(), 13);
    assert_eq!(STUB_EXPORTS.len(), 155);
    assert_eq!(TOTAL_EXPORTS, 168);
}

#[test]
fn implemented_exports_have_the_spec_signatures() {
    let expected: [(&str, &[SpecArg]); 13] = [
        ("ApphelpCheckInstallShieldPackage", &[Ptr, Wstr]),
        ("ApphelpCheckMsiPackage", &[Ptr, Wstr]),
        ("ApphelpCheckShellObject", &[Ptr, Long, Ptr]),
        ("SdbCloseDatabase", &[Ptr]),
        ("SdbCreateDatabase", &[Wstr, Long]),
        ("SdbGetAppPatchDir", &[Long, Ptr, Long]),
        ("SdbGetFirstChild", &[Ptr, Long]),
        ("SdbGetPermLayerKeys", &[Wstr, Ptr, Ptr, Long]),
        ("SdbInitDatabase", &[Long, Wstr]),
        ("SdbOpenDatabase", &[Wstr, Long]),
        ("SdbSetPermLayerKeys", &[Wstr, Wstr, Long]),
        ("SetPermLayerState", &[Wstr, Ptr, Ptr, Long, Long]),
        ("ShimFlushCache", &[Ptr, Ptr, Str, Long]),
    ];
    for (export, (name, args)) in IMPLEMENTED_EXPORTS.iter().zip(expected) {
        assert_eq!(export.name, name);
        assert_eq!(export.args, args);
    }
}

#[test]
fn export_kind_classifies_implemented_and_stub_names() {
    match export_kind("SdbGetAppPatchDir") {
        Some(ExportKind::Implemented(e)) => assert_eq!(e.args, [Long, Ptr, Long]),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(export_kind("SdbGetNextChild"), Some(ExportKind::Stub));
    assert_eq!(export_kind("NotAnApphelpExport"), None);
}

#[test]
fn export_kind_is_case_sensitive_like_getprocaddress() {
    assert_eq!(export_kind("sdbgetnextchild"), None);
    assert_eq!(export_kind("shimflushcache"), None);
}

#[test]
fn every_export_has_exactly_one_kind() {
    for name in STUB_EXPORTS {
        assert_eq!(export_kind(name), Some(ExportKind::Stub));
    }
    for export in IMPLEMENTED_EXPORTS {
        assert_eq!(
            export_kind(export.name),
            Some(ExportKind::Implemented(export))
        );
    }
}
