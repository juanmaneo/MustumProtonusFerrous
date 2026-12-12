//! Edge-case tests for the ported msisys.ocx logic.
//!
//! Not every expectation is oracle-derived; the ones that aren't say so in a comment.

use super::*;

#[test]
fn constants_are_pinned() {
    // Not oracle-derived: the value from include/winerror.h. The harness used the same value.
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111u32 as i32);
}

#[test]
fn returned_hresult_is_failed() {
    // Not oracle-derived: the severity bit is set, so the value is negative and FAILED() is true.
    assert!(dll_get_class_object(std::ptr::null(), std::ptr::null(), std::ptr::null_mut()) < 0);
}

#[test]
fn spec_exports_match_msisys_ocx_spec() {
    // Not oracle-derived: the four lines of dlls/msisys.ocx/msisys.ocx.spec.
    assert_eq!(
        export_kind("DllCanUnloadNow"),
        Some(ExportKind::PrivateWithoutBody)
    );
    assert_eq!(
        export_kind("DllGetClassObject"),
        Some(ExportKind::PrivateImplemented)
    );
    assert_eq!(
        export_kind("DllRegisterServer"),
        Some(ExportKind::PrivateWithoutBody)
    );
    assert_eq!(
        export_kind("DllUnregisterServer"),
        Some(ExportKind::PrivateWithoutBody)
    );
    assert_eq!(
        EXPORTS.map(|export| (export.name, export.ordinal)),
        [
            ("DllCanUnloadNow", 1),
            ("DllGetClassObject", 2),
            ("DllRegisterServer", 3),
            ("DllUnregisterServer", 4),
        ]
    );
    assert_eq!(IMPORTS, ["uuid"]);
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}

#[test]
fn names_outside_the_spec_are_not_exports() {
    // Not oracle-derived: exact, case-sensitive matches only, with no trimming.
    for name in [
        "",
        "dllgetclassobject",
        "DllGetClassObject ",
        "DllGetClassObject2",
        "DllMain",
    ] {
        assert_eq!(export_kind(name), None, "{name:?}");
    }
}
