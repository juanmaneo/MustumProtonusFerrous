use mpf_amsi::{
    amsi_stub_exception, StubException, AMSI_DLL_NAME, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};

#[test]
fn amsi_uac_scan_stub_raises_named_noncontinuable_wine_exception() {
    let expected = Some(StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        argument_count: 2,
        module: AMSI_DLL_NAME,
        function: "AmsiUacScan",
    });

    assert_eq!(
        amsi_stub_exception("AmsiUacScan"),
        expected,
        "AmsiUacScan should report its Wine stub exception"
    );
}

#[test]
fn implemented_amsi_exports_do_not_raise_a_stub_exception() {
    assert_eq!(
        amsi_stub_exception("AmsiScanBuffer"),
        None,
        "implemented AMSI exports should not be classified as stubs"
    );
}

#[test]
fn unknown_exports_do_not_raise_a_stub_exception() {
    assert_eq!(
        amsi_stub_exception("NotAnAmsiExport"),
        None,
        "unknown exports should not be classified as stubs"
    );
}
