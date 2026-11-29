//! Stub record expectations from Wine's `__wine_spec_unimplemented_stub` in
//! `dlls/ntdll/exception.c`, with names from `d3dcompiler_33.spec` and `Makefile.in`.
//! These expectations are source-derived, not captured from a separate oracle run.

use super::*;

#[test]
fn stub_exports_match_wine_records() {
    assert_eq!(
        d3d_disassemble_effect(),
        StubException {
            code: 0x8000_0100,
            flags: 0x01,
            number_parameters: 2,
            module: "d3dcompiler_33.dll",
            function: "D3DDisassembleEffect",
        }
    );
    assert_eq!(
        debug_set_mute(),
        StubException {
            code: 0x8000_0100,
            flags: 0x01,
            number_parameters: 2,
            module: "d3dcompiler_33.dll",
            function: "DebugSetMute",
        }
    );
}

#[test]
fn stub_body_preserves_names() {
    for (module, function) in [("other.dll", "OtherExport"), ("", "")] {
        assert_eq!(
            wine_spec_unimplemented_stub(module, function),
            StubException {
                code: 0x8000_0100,
                flags: 0x01,
                number_parameters: 2,
                module,
                function,
            }
        );
    }
}
