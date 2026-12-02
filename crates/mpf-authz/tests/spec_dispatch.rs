//! Public-API tests for the `authz.spec` export table and name-based dispatch.
//!
//! Expectations come from `dlls/authz/authz.spec` (argument types, stub entries). Stack sizes
//! follow winebuild's i386 stdcall rule: `long`, `ptr` and `wstr` take 4 bytes, `int64` takes 8.

use mpf_authz::{
    authz_export_call, authz_spec_export, AuthzError, CallOutcome, SpecArg, SpecExport,
    AUTHZ_SPEC_STDCALL_EXPORTS, AUTHZ_SPEC_STUB_EXPORTS, ERROR_CALL_NOT_IMPLEMENTED,
    EXCEPTION_WINE_STUB,
};
use SpecArg::{Int64, Long, Ptr, Wstr};

#[test]
fn spec_declares_seven_stdcall_and_thirty_five_stub_exports() {
    assert_eq!(AUTHZ_SPEC_STDCALL_EXPORTS.len(), 7);
    assert_eq!(AUTHZ_SPEC_STUB_EXPORTS.len(), 35);
}

#[test]
fn stdcall_signatures_match_spec() {
    let expected: [(&str, &[SpecArg]); 7] = [
        (
            "AuthzAccessCheck",
            &[Long, Long, Ptr, Long, Ptr, Ptr, Long, Ptr, Ptr],
        ),
        ("AuthzFreeContext", &[Long]),
        ("AuthzFreeResourceManager", &[Ptr]),
        (
            "AuthzInitializeContextFromSid",
            &[Long, Ptr, Long, Ptr, Int64, Ptr, Ptr],
        ),
        (
            "AuthzInitializeContextFromToken",
            &[Long, Long, Long, Ptr, Int64, Ptr, Ptr],
        ),
        (
            "AuthzInitializeResourceManager",
            &[Long, Ptr, Ptr, Ptr, Wstr, Ptr],
        ),
        ("AuthzInstallSecurityEventSource", &[Long, Ptr]),
    ];
    for (name, args) in expected {
        let export = AUTHZ_SPEC_STDCALL_EXPORTS
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("{name} missing from stdcall table"));
        assert_eq!(export.args, args, "args of {name}");
    }
}

#[test]
fn stdcall_stack_bytes_follow_i386_rule() {
    let bytes = |name: &str| match authz_spec_export(name) {
        Some(SpecExport::Stdcall(e)) => e.stack_bytes_i386(),
        other => panic!("{name}: unexpected {other:?}"),
    };
    assert_eq!(bytes("AuthzAccessCheck"), 36);
    assert_eq!(bytes("AuthzFreeContext"), 4);
    assert_eq!(bytes("AuthzFreeResourceManager"), 4);
    assert_eq!(bytes("AuthzInitializeContextFromSid"), 32);
    assert_eq!(bytes("AuthzInitializeContextFromToken"), 32);
    assert_eq!(bytes("AuthzInitializeResourceManager"), 24);
    assert_eq!(bytes("AuthzInstallSecurityEventSource"), 8);
}

#[test]
fn export_lookup_classifies_names() {
    assert!(matches!(
        authz_spec_export("AuthzFreeContext"),
        Some(SpecExport::Stdcall(_))
    ));
    assert_eq!(
        authz_spec_export("AuthziSourceAudit"),
        Some(SpecExport::Stub)
    );
    assert_eq!(authz_spec_export("AuthzNope"), None);
    assert_eq!(authz_spec_export("authzfreecontext"), None);
    assert_eq!(authz_spec_export(""), None);
}

#[test]
fn stdcall_export_call_sets_last_error_and_returns_false() {
    for export in AUTHZ_SPEC_STDCALL_EXPORTS {
        let mut slot = 5;
        let outcome = authz_export_call(export.name, &mut slot);
        assert_eq!(outcome, Ok(CallOutcome::Returned(false)), "{}", export.name);
        assert_eq!(slot, ERROR_CALL_NOT_IMPLEMENTED, "{}", export.name);
    }
}

#[test]
fn stub_export_call_raises_wine_stub_and_leaves_last_error() {
    for name in AUTHZ_SPEC_STUB_EXPORTS {
        let mut slot = 77;
        match authz_export_call(name, &mut slot) {
            Ok(CallOutcome::Exception(e)) => {
                assert_eq!(e.code, EXCEPTION_WINE_STUB);
                assert_eq!(e.function, *name);
            }
            other => panic!("{name}: unexpected {other:?}"),
        }
        assert_eq!(slot, 77, "{name} must not touch last error");
    }
}

#[test]
fn unknown_export_call_is_a_typed_error() {
    let mut slot = 9;
    let err = authz_export_call("AuthzNope", &mut slot).unwrap_err();
    assert_eq!(
        err,
        AuthzError::UnknownExport {
            name: "AuthzNope".to_string()
        }
    );
    assert_eq!(slot, 9);
    assert!(err.to_string().contains("AuthzNope"));
}
