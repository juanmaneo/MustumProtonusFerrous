use mpf_authz::{authz_spec_unimplemented_stub, is_authz_spec_stub, AUTHZ_SPEC_STUB_EXPORTS};

#[test]
fn source_spec_stub_exports_are_recognized_and_use_wine_stub_behavior() {
    for export in AUTHZ_SPEC_STUB_EXPORTS {
        assert!(
            is_authz_spec_stub(export),
            "{export} should be an @ stub export"
        );
        let exception = authz_spec_unimplemented_stub(export);
        assert_eq!(
            exception.module, "authz.dll",
            "stub module should match Wine's spec"
        );
        assert_eq!(
            exception.function, *export,
            "stub should preserve the export name"
        );
    }
}

#[test]
fn stdcall_exports_and_unknown_names_are_not_spec_stubs() {
    for export in [
        "AuthzAccessCheck",
        "AuthzFreeContext",
        "AuthzFreeResourceManager",
        "AuthzInitializeContextFromSid",
        "AuthzInitializeContextFromToken",
        "AuthzInitializeResourceManager",
        "AuthzInstallSecurityEventSource",
        "AuthzUnknownExport",
        "authzcachedaccesscheck",
    ] {
        assert!(
            !is_authz_spec_stub(export),
            "{export} should not be recognized as an @ stub export"
        );
    }
}
