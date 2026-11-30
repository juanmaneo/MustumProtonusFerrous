use mpf_cryptdll::{
    resolve_export, ExportResolution, StubException, EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

#[test]
fn resolves_stub_exports_to_the_wine_exception_record() {
    let stub_names = [
        "CDBuildIntegrityVect",
        "CDBuildVect",
        "CDFindCommonCSystem",
        "CDFindCommonCSystemWithKey",
        "CDGenerateRandomBits",
        "CDLocateCSystem",
        "CDLocateCheckSum",
        "CDLocateRng",
        "CDRegisterCSystem",
        "CDRegisterCheckSum",
        "CDRegisterRng",
    ];

    for function in stub_names {
        assert_eq!(
            resolve_export(function),
            Some(ExportResolution::Stub(StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: 2,
                module: "cryptdll.dll",
                function,
            })),
            "stub export should resolve to its Wine stub exception"
        );
    }
}

#[test]
fn resolves_md5_exports_to_their_advapi32_forward_targets() {
    let forwarded_exports = [
        ("MD5Final", "advapi32.MD5Final"),
        ("MD5Init", "advapi32.MD5Init"),
        ("MD5Update", "advapi32.MD5Update"),
    ];

    for (name, target) in forwarded_exports {
        assert_eq!(
            resolve_export(name),
            Some(ExportResolution::Forward(target)),
            "MD5 export should resolve to its advapi32 target"
        );
    }
}

#[test]
fn unknown_and_case_mismatched_exports_do_not_resolve() {
    assert_eq!(resolve_export("cdbuildvect"), None);
    assert_eq!(resolve_export("MD5Init "), None);
    assert_eq!(resolve_export("NotAnExport"), None);
}
