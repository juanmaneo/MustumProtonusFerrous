//! Edge-case tests for the ported dxtrans logic.
//!
//! Not every expectation is oracle-derived; the ones that aren't say so in a comment.

use super::*;

#[test]
fn class_not_available_constant_matches_winerror() {
    // Oracle-derived: CLASS_E_CLASSNOTAVAILABLE is 0x80040111 in the harness.
    assert_eq!(CLASS_E_CLASSNOTAVAILABLE, 0x8004_0111);
    // Not oracle-derived: an HRESULT failure has the severity bit set.
    assert_ne!(CLASS_E_CLASSNOTAVAILABLE & 0x8000_0000, 0);
}

#[test]
fn dll_get_class_object_ignores_every_argument_combination() {
    // Not oracle-derived: the Wine body never inspects its inputs, so every
    // combination of NULL/non-NULL pointers returns the same HRESULT.
    let guid = [0xffu8; 16];
    for clsid in [None, Some(&guid)] {
        for riid in [None, Some(&guid)] {
            for out in [false, true] {
                assert_eq!(
                    dll_get_class_object(clsid, riid, out),
                    CLASS_E_CLASSNOTAVAILABLE
                );
            }
        }
    }
}

#[test]
fn stub_exception_flags_are_noncontinuable() {
    // Not oracle-derived: the flags are the noncontinuable bit the stub passes.
    assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
}

#[test]
fn stub_exception_is_independent_of_function_name() {
    // Not oracle-derived: an unknown name still yields the same exception,
    // because the Wine stub only forwards its arguments.
    let known = unimplemented_stub("dxtrans.dll", STUB_EXPORTS[0]);
    let unknown = unimplemented_stub("dxtrans.dll", "NoSuchExport");
    assert_eq!(known.code, unknown.code);
    assert_eq!(known.flags, unknown.flags);
    assert_eq!(unknown.function, "NoSuchExport");
}

#[test]
fn stub_exports_table_is_unique_and_nonempty() {
    // Not oracle-derived: a sanity check on the spec-derived name table.
    assert_eq!(STUB_EXPORTS.len(), 19);
    for (i, a) in STUB_EXPORTS.iter().enumerate() {
        for b in &STUB_EXPORTS[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn stub_exports_come_from_the_spec_in_order() {
    // Not oracle-derived: the table must be exactly the `@ stub` lines of
    // dxtrans.spec, in spec order. The six DirectX transforms appear once per
    // architecture and DllEnumClassObjects once, for 19 entries.
    assert_eq!(
        STUB_EXPORTS[0],
        "?DXConstOverArray@@YAXPAVDXPMSAMPLE@@ABV1@K@Z"
    );
    assert_eq!(
        STUB_EXPORTS[2],
        "?DXConstOverArray@@YAXPEAVDXPMSAMPLE@@AEBV1@K@Z"
    );
    assert_eq!(STUB_EXPORTS[18], "DllEnumClassObjects");
    let demangled: Vec<&str> = STUB_EXPORTS
        .iter()
        .map(|n| n.split("@@").next().unwrap())
        .collect();
    for function in [
        "?DXConstOverArray",
        "?DXConstUnderArray",
        "?DXDitherArray",
        "?DXLinearInterpolateArray",
        "?DXOverArray",
        "?DXOverArrayMMX",
    ] {
        assert_eq!(demangled.iter().filter(|n| **n == function).count(), 3);
    }
    assert_eq!(
        demangled
            .iter()
            .filter(|n| **n == "DllEnumClassObjects")
            .count(),
        1
    );
}

#[test]
fn winecrt0_defaults_match_their_bodies() {
    // Not oracle-derived: DllCanUnloadNow (libs/winecrt0/dll_canunload.c)
    // returns S_FALSE; DllRegisterServer and DllUnregisterServer
    // (libs/winecrt0/dll_register.c) return the initial S_OK of
    // __wine_register_resources, because dxtrans has no WINE_REGISTRY
    // resources (no RC_SRCS in its Makefile.in).
    assert_eq!(S_OK, 0);
    assert_eq!(S_FALSE, 1);
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
    // Not oracle-derived: an HRESULT success has the severity bit clear.
    assert_eq!(S_OK & 0x8000_0000, 0);
    assert_eq!(S_FALSE & 0x8000_0000, 0);
}
