use mpf_xpssvcs::{
    invoke_export, unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB, MODULE, STUB_EXPORTS,
};

#[test]
fn exception_codes_match_wine_headers() {
    // include/winternl.h: EXCEPTION_WINE_STUB; include/winnt.h: EXCEPTION_NONCONTINUABLE.
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
}

#[test]
fn unimplemented_stub_builds_the_record_from_ntdll_exception_c() {
    // dlls/ntdll/exception.c: __wine_spec_unimplemented_stub fills code, flags,
    // NumberParameters = 2, and ExceptionInformation[0..2] = (module, function).
    assert_eq!(
        unimplemented_stub("xpssvcs.dll", "DDLogHelper"),
        StubException {
            code: 0x8000_0100,
            flags: 0x01,
            number_parameters: 2,
            module: "xpssvcs.dll",
            function: "DDLogHelper",
        }
    );
}

#[test]
fn unimplemented_stub_passes_names_through_unchanged() {
    // Not oracle-derived: the port passes its arguments through without validation.
    let empty = unimplemented_stub("", "");
    assert_eq!(empty.module, "");
    assert_eq!(empty.function, "");

    let other = unimplemented_stub("other.dll", "CreateSeekableBuffer");
    assert_eq!(other.module, "other.dll");
    assert_eq!(other.function, "CreateSeekableBuffer");
}

#[test]
fn every_declared_export_raises_the_stub_record() {
    // xpssvcs.spec declares every export as `@ stub`; winebuild routes each one to
    // __wine_spec_unimplemented_stub with the spec file name and the export name.
    for name in STUB_EXPORTS {
        assert_eq!(
            invoke_export(name),
            Some(unimplemented_stub(MODULE, name)),
            "{name} should raise the unimplemented-stub record",
        );
    }
}

#[test]
fn invoke_export_rejects_unknown_and_inexact_names() {
    // Not oracle-derived: lookup is exact and case-sensitive.
    assert_eq!(invoke_export(""), None);
    assert_eq!(invoke_export("ddloghelper"), None);
    assert_eq!(invoke_export("DDLogHelper "), None);
    assert_eq!(invoke_export("NoSuchExport"), None);
}
