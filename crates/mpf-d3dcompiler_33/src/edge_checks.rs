//! Spec-derived tests for the export table and its lookups.

use super::*;

#[test]
fn constants_are_pinned() {
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
}

#[test]
fn export_table_matches_spec_order() {
    use ExportKind::{Stdcall, Stub};

    assert_eq!(
        EXPORTS,
        [
            ("D3DCompileFromMemory", Stdcall, "D3DCompile"),
            ("D3DDisassembleCode", Stdcall, "D3DDisassemble"),
            ("D3DDisassembleEffect", Stub, "D3DDisassembleEffect"),
            ("D3DGetCodeDebugInfo", Stdcall, "D3DGetDebugInfo"),
            (
                "D3DGetInputAndOutputSignatureBlob",
                Stdcall,
                "D3DGetInputAndOutputSignatureBlob",
            ),
            (
                "D3DGetInputSignatureBlob",
                Stdcall,
                "D3DGetInputSignatureBlob"
            ),
            (
                "D3DGetOutputSignatureBlob",
                Stdcall,
                "D3DGetOutputSignatureBlob",
            ),
            ("D3DPreprocessFromMemory", Stdcall, "D3DPreprocess"),
            ("D3DReflectCode", Stdcall, "D3DReflect"),
            ("DebugSetMute", Stub, "DebugSetMute"),
        ]
    );
}

#[test]
fn export_lookups_follow_the_table() {
    for (name, kind, target) in EXPORTS {
        assert_eq!(export_kind(name), Some(kind), "{name}");
        assert_eq!(implementation_name(name), Some(target), "{name}");
    }

    for name in ["debugsetmute", "D3DCompile", ""] {
        assert_eq!(export_kind(name), None, "{name:?}");
        assert_eq!(implementation_name(name), None, "{name:?}");
    }
}
