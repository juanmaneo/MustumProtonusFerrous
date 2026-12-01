//! Wine-derived stub test vectors and export expectations for `d3dcompiler_46`.
//!
//! Stub records were captured from `target/canon/d3dcompiler_46/harness.c`, which exercises the
//! unmodified `__wine_spec_unimplemented_stub` body from `dlls/ntdll/exception.c` through the nine
//! `@ stub` records in `dlls/d3dcompiler_46/d3dcompiler_46.spec`. The harness uses Windows record
//! shims and `longjmp` to escape the stub's exception loop, and was run with
//! `gcc -fsanitize=address,undefined -g`. All nine rows recorded code `0x8000_0100u32 as i32`,
//! flags `1`, and two parameters; ASan and UBSan reported no findings.
//!
//! The export table test below follows Wine's `d3dcompiler_46.spec`; its parent-source and compiler
//! version expectations follow `d3dcompiler_46/Makefile.in` (`PARENTSRC` and `EXTRADEFS`).

use super::*;

#[test]
fn oracle_stub_exports_match_record_rows() {
    let cases = [
        (debug_set_mute(), "DebugSetMute"),
        (d3d_compress_shaders(), "D3DCompressShaders"),
        (d3d_decompress_shaders(), "D3DDecompressShaders"),
        (d3d_disassemble_10_effect(), "D3DDisassemble10Effect"),
        (d3d_disassemble_11_trace(), "D3DDisassemble11Trace"),
        (d3d_disassemble_region(), "D3DDisassembleRegion"),
        (
            d3d_get_trace_instruction_offsets(),
            "D3DGetTraceInstructionOffsets",
        ),
        (d3d_return_failure_1(), "D3DReturnFailure1"),
        (d3d_set_blob_part(), "D3DSetBlobPart"),
    ];

    for (record, function) in cases {
        assert_eq!(
            record,
            StubException {
                code: 0x8000_0100,
                flags: 1,
                number_parameters: 2,
                module: "d3dcompiler_46.dll",
                function,
            }
        );
    }
}

#[test]
fn export_table_matches_wine_spec_order_and_parent_targets() {
    use ExportKind::{Private, Stdcall, Stub};

    assert_eq!(
        EXPORTS,
        [
            ("D3DAssemble", Private, Some("D3DAssemble")),
            ("D3DCompile", Stdcall, Some("D3DCompile")),
            ("D3DCompile2", Stdcall, Some("D3DCompile2")),
            ("D3DCompileFromFile", Stdcall, Some("D3DCompileFromFile")),
            ("D3DCompressShaders", Stub, None),
            ("D3DCreateBlob", Stdcall, Some("D3DCreateBlob")),
            ("D3DDecompressShaders", Stub, None),
            ("D3DDisassemble", Stdcall, Some("D3DDisassemble")),
            ("D3DDisassemble10Effect", Stub, None),
            ("D3DDisassemble11Trace", Stub, None),
            ("D3DDisassembleRegion", Stub, None),
            ("D3DGetBlobPart", Stdcall, Some("D3DGetBlobPart")),
            ("D3DGetDebugInfo", Stdcall, Some("D3DGetDebugInfo")),
            (
                "D3DGetInputAndOutputSignatureBlob",
                Stdcall,
                Some("D3DGetInputAndOutputSignatureBlob")
            ),
            (
                "D3DGetInputSignatureBlob",
                Stdcall,
                Some("D3DGetInputSignatureBlob")
            ),
            (
                "D3DGetOutputSignatureBlob",
                Stdcall,
                Some("D3DGetOutputSignatureBlob")
            ),
            ("D3DGetTraceInstructionOffsets", Stub, None),
            ("D3DPreprocess", Stdcall, Some("D3DPreprocess")),
            ("D3DReadFileToBlob", Stdcall, Some("D3DReadFileToBlob")),
            ("D3DReflect", Stdcall, Some("D3DReflect")),
            ("D3DReturnFailure1", Stub, None),
            ("D3DSetBlobPart", Stub, None),
            ("D3DStripShader", Stdcall, Some("D3DStripShader")),
            ("D3DWriteBlobToFile", Stdcall, Some("D3DWriteBlobToFile")),
            ("DebugSetMute", Stub, None),
        ]
    );
}

#[test]
fn public_parent_lookup_resolves_into_version_46_parent_sources() {
    assert_eq!(PARENT_SOURCE, "../d3dcompiler_43");
    assert_eq!(D3D_COMPILER_VERSION, 46);

    for (export, kind, parent_symbol) in EXPORTS {
        assert_eq!(export_kind(export), Some(kind), "{export} kind");
        assert_eq!(
            parent_implementation(export),
            parent_symbol.map(|symbol| ParentImplementation {
                source: "../d3dcompiler_43",
                symbol,
                compiler_version: 46,
            }),
            "{export}"
        );
    }

    assert_eq!(
        parent_implementation("D3DCompile"),
        Some(ParentImplementation {
            source: "../d3dcompiler_43",
            symbol: "D3DCompile",
            compiler_version: 46,
        })
    );
    assert_eq!(
        parent_implementation("D3DAssemble"),
        Some(ParentImplementation {
            source: "../d3dcompiler_43",
            symbol: "D3DAssemble",
            compiler_version: 46,
        })
    );
    assert_eq!(parent_implementation("D3DCompressShaders"), None);
    assert_eq!(parent_implementation("d3dcompile"), None);
    assert_eq!(parent_implementation("NotAnExport"), None);
    assert_eq!(export_kind("NotAnExport"), None);
}
