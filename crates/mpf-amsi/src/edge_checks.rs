//! Edge-case tests for the ported amsi logic.
//!
//! These cover the export table, the handle and result constants, out-parameter
//! overwrite behaviour, and the stub exception record. Expectations that are not
//! oracle-derived say so in a comment.

use super::*;

#[test]
fn export_table_matches_amsi_spec() {
    // Not oracle-derived: classification read from dlls/amsi/amsi.spec.
    for name in [
        "AmsiCloseSession",
        "AmsiInitialize",
        "AmsiOpenSession",
        "AmsiScanBuffer",
        "AmsiScanString",
        "AmsiUninitialize",
    ] {
        assert_eq!(export_kind(name), Some(ExportKind::Implemented));
    }
    for name in [
        "AmsiUacInitialize",
        "AmsiUacScan",
        "AmsiUacUninitialize",
        "DllGetClassObject",
    ] {
        assert_eq!(export_kind(name), Some(ExportKind::Stub));
    }
    for name in [
        "DllCanUnloadNow",
        "DllRegisterServer",
        "DllUnregisterServer",
    ] {
        assert_eq!(export_kind(name), Some(ExportKind::PrivateWithoutBody));
    }
}

#[test]
fn stdcall_argument_counts_match_amsi_spec() {
    // Parameter counts are declared by dlls/amsi/amsi.spec; @ stub entries have no signature.
    for (name, count) in [
        ("AmsiCloseSession", 2),
        ("AmsiInitialize", 2),
        ("AmsiOpenSession", 2),
        ("AmsiScanBuffer", 6),
        ("AmsiScanString", 5),
        ("AmsiUninitialize", 1),
        ("DllCanUnloadNow", 0),
        ("DllRegisterServer", 0),
        ("DllUnregisterServer", 0),
    ] {
        assert_eq!(stdcall_argument_count(name), Some(count), "{name}");
    }
    for name in [
        "AmsiUacInitialize",
        "AmsiUacScan",
        "AmsiUacUninitialize",
        "DllGetClassObject",
        "not-an-export",
    ] {
        assert_eq!(stdcall_argument_count(name), None, "{name}");
    }
}

#[test]
fn stdcall_parameter_types_match_amsi_spec() {
    // Not oracle-derived: parameter types are read from dlls/amsi/amsi.spec.
    use SpecType::{Long, Ptr, Wstr};
    assert_eq!(
        stdcall_parameters("AmsiCloseSession"),
        Some(&[Ptr, Ptr][..])
    );
    assert_eq!(stdcall_parameters("AmsiInitialize"), Some(&[Wstr, Ptr][..]));
    assert_eq!(stdcall_parameters("AmsiOpenSession"), Some(&[Ptr, Ptr][..]));
    assert_eq!(
        stdcall_parameters("AmsiScanBuffer"),
        Some(&[Ptr, Ptr, Long, Wstr, Ptr, Ptr][..])
    );
    assert_eq!(
        stdcall_parameters("AmsiScanString"),
        Some(&[Ptr, Wstr, Wstr, Ptr, Ptr][..])
    );
    assert_eq!(stdcall_parameters("AmsiUninitialize"), Some(&[Ptr][..]));
    assert_eq!(stdcall_parameters("DllCanUnloadNow"), Some(&[][..]));
    assert_eq!(stdcall_parameters("AmsiUacScan"), None);
}

#[test]
fn stdcall_stack_bytes_follow_i386_slot_rule() {
    // Not oracle-derived: winebuild's i386 rule gives each ptr, wstr and long parameter one
    // 4-byte stack slot. The rule was applied by hand; winebuild was not run.
    for (name, bytes) in [
        ("AmsiCloseSession", 8),
        ("AmsiInitialize", 8),
        ("AmsiOpenSession", 8),
        ("AmsiScanBuffer", 24),
        ("AmsiScanString", 20),
        ("AmsiUninitialize", 4),
        ("DllCanUnloadNow", 0),
        ("DllRegisterServer", 0),
        ("DllUnregisterServer", 0),
    ] {
        assert_eq!(stdcall_stack_bytes_i386(name), Some(bytes), "{name}");
    }
    assert_eq!(stdcall_stack_bytes_i386("AmsiUacInitialize"), None);
}

#[test]
fn export_table_rejects_unknown_and_near_miss_names() {
    // Not oracle-derived. Matching is exact and case-sensitive; DllMain is not in amsi.spec.
    for name in [
        "",
        "amsiinitialize",
        "AmsiInitialize ",
        "AmsiUac",
        "DllMain",
    ] {
        assert_eq!(export_kind(name), None);
    }
}

#[test]
fn export_kind_derived_impls() {
    // Calls the derived impls directly; assert_eq! only formats on failure.
    let kind = ExportKind::Stub;
    assert_eq!(Clone::clone(&kind), kind);
    assert!(format!("{kind:?}").contains("Stub"));
    assert!(format!("{:?}", ExportKind::PrivateWithoutBody).contains("PrivateWithoutBody"));
}

const _: () = assert!(
    AMSI_RESULT_CLEAN < AMSI_RESULT_NOT_DETECTED
        && AMSI_RESULT_NOT_DETECTED < AMSI_RESULT_BLOCKED_BY_ADMIN_START
        && AMSI_RESULT_BLOCKED_BY_ADMIN_START <= AMSI_RESULT_BLOCKED_BY_ADMIN_END
        && AMSI_RESULT_BLOCKED_BY_ADMIN_END < AMSI_RESULT_DETECTED
);

#[test]
fn constants_are_pinned() {
    // Not oracle-derived: values from include/amsi.idl and include/winerror.h.
    assert_eq!(S_OK, 0);
    assert_eq!(AMSI_RESULT_CLEAN, 0x00);
    assert_eq!(AMSI_RESULT_NOT_DETECTED, 0x01);
    assert_eq!(AMSI_RESULT_BLOCKED_BY_ADMIN_START, 0x4000);
    assert_eq!(AMSI_RESULT_BLOCKED_BY_ADMIN_END, 0x4fff);
    assert_eq!(AMSI_RESULT_DETECTED, 0x8000);
    assert_eq!(FAKE_HANDLE, 0xdead_beef);
    assert_eq!(AMSI_DLL_NAME, "amsi.dll");
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
}

#[test]
fn out_pointers_are_overwritten_regardless_of_prior_value() {
    // Not oracle-derived: the prior values 0 and the maximum are boundaries that the
    // harness did not capture. The C bodies store unconditionally, so they must be overwritten.
    for prior in [0, FAKE_HANDLE, usize::MAX] {
        let mut ctx = prior;
        assert_eq!(amsi_initialize(None, &mut ctx), S_OK);
        assert_eq!(ctx, FAKE_HANDLE);
        let mut sess = prior;
        assert_eq!(amsi_open_session(prior, &mut sess), S_OK);
        assert_eq!(sess, FAKE_HANDLE);
    }
    for prior in [0, AMSI_RESULT_NOT_DETECTED, u32::MAX] {
        let mut res = prior;
        assert_eq!(
            amsi_scan_buffer(prior as usize, None, 0, None, prior as usize, &mut res),
            S_OK
        );
        assert_eq!(res, AMSI_RESULT_NOT_DETECTED);
        let mut res = prior;
        assert_eq!(
            amsi_scan_string(prior as usize, None, None, prior as usize, &mut res),
            S_OK
        );
        assert_eq!(res, AMSI_RESULT_NOT_DETECTED);
    }
}

#[test]
fn nullable_out_pointer_models_wines_unconditional_dereference() {
    // `main.c` writes through each out pointer without checking it. The oracle captured
    // AmsiInitialize(NULL) as a sanitizer fault; the other three stores have the same form.
    assert_eq!(try_amsi_initialize(None, None), Err(NullOutPointer));
    assert_eq!(try_amsi_open_session(0, None), Err(NullOutPointer));
    assert_eq!(
        try_amsi_scan_buffer(0, None, 0, None, 0, None),
        Err(NullOutPointer)
    );
    assert_eq!(
        try_amsi_scan_string(0, None, None, 0, None),
        Err(NullOutPointer)
    );

    // A non-NULL pointer still follows the ordinary source behavior.
    let mut context = 0;
    assert_eq!(try_amsi_initialize(None, Some(&mut context)), Ok(S_OK));
    assert_eq!(context, FAKE_HANDLE);
    let mut result = 0;
    assert_eq!(
        try_amsi_scan_buffer(FAKE_HANDLE, None, 0, None, FAKE_HANDLE, Some(&mut result)),
        Ok(S_OK)
    );
    assert_eq!(result, AMSI_RESULT_NOT_DETECTED);
}

#[test]
fn fake_handle_is_non_null() {
    // Not oracle-derived. A NULL handle would look like "no context" to callers.
    assert_ne!(FAKE_HANDLE, 0);
}

#[test]
fn stub_exception_keeps_empty_and_long_names() {
    // Not oracle-derived: boundary values for the string arguments.
    let e = wine_spec_unimplemented_stub("", "");
    assert_eq!((e.module, e.function), ("", ""));
    let long = "X".repeat(4096);
    let e = wine_spec_unimplemented_stub(&long, &long);
    assert_eq!(e.module.len(), 4096);
    assert_eq!(e.function.len(), 4096);
}

#[test]
fn stub_exception_derived_impls() {
    // Calls the derived impls directly; assert_eq! only formats on failure.
    let e = wine_spec_unimplemented_stub(AMSI_DLL_NAME, "DllGetClassObject");
    assert_eq!(Clone::clone(&e), e);
    assert!(format!("{e:?}").contains("DllGetClassObject"));
}

#[test]
fn stub_exception_declares_two_arguments() {
    // args[2] in libs/winecrt0/stub.c; the oracle captured nargs=2 for every stub.
    let e = wine_spec_unimplemented_stub(AMSI_DLL_NAME, "AmsiUacScan");
    assert_eq!(e.argument_count, 2);
}
