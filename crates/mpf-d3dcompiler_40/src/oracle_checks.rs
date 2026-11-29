//! Oracle-derived test vectors for the ported d3dcompiler_40 stub records.
//!
//! `__wine_spec_unimplemented_stub` (`dlls/ntdll/exception.c`, lines 504-516) populates
//! `EXCEPTION_WINE_STUB` (`0x8000_0100`), `EXCEPTION_NONCONTINUABLE` (`1`),
//! `NumberParameters = 2`, the DLL module name (`"d3dcompiler_40.dll"` from
//! `dlls/d3dcompiler_40/Makefile.in`), and the stub function name from
//! `dlls/d3dcompiler_40/d3dcompiler_40.spec`.
//!
//! The C bodies of the stdcall exports are in `dlls/d3dcompiler_43` (PARENTSRC), so there
//! are no oracle vectors for them here.

use super::*;

/// Expected stub output: `(function, code, flags, number_parameters, module, function)`.
const ORACLE: [(&str, u32, u32, u32, &str, &str); 3] = [
    (
        "DebugSetMute",
        0x8000_0100,
        1,
        2,
        "d3dcompiler_40.dll",
        "DebugSetMute",
    ),
    (
        "D3DDisassemble10Effect",
        0x8000_0100,
        1,
        2,
        "d3dcompiler_40.dll",
        "D3DDisassemble10Effect",
    ),
    (
        "D3DReturnFailure1",
        0x8000_0100,
        1,
        2,
        "d3dcompiler_40.dll",
        "D3DReturnFailure1",
    ),
];

fn record(function: &str) -> StubException {
    stub_exception(function).expect("oracle stub")
}

#[test]
fn stub_records_match_the_harness() {
    for (function, code, flags, params, module, name) in ORACLE {
        let got = record(function);
        assert_eq!(got.code, code, "{function} code");
        assert_eq!(got.flags, flags, "{function} flags");
        assert_eq!(got.number_parameters, params, "{function} parameters");
        assert_eq!(got.module, module, "{function} module");
        assert_eq!(got.function, name, "{function} function name");
    }
}

#[test]
fn stub_functions_match_the_harness() {
    assert_eq!(debug_set_mute(), record("DebugSetMute"));
    assert_eq!(d3d_disassemble10_effect(), record("D3DDisassemble10Effect"));
    assert_eq!(d3d_return_failure1(), record("D3DReturnFailure1"));
}

#[test]
fn spec_stubs_match_the_harness() {
    for (function, ..) in ORACLE {
        let entry = export(function).expect("spec entry");
        assert_eq!(entry.kind, Kind::Stub, "{function} must be a @ stub");
    }
}
