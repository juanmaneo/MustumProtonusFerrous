//! The parent of the `d3dcompiler_33..47` family. Wine builds every `dlls/d3dcompiler_NN` from
//! the `dlls/d3dcompiler_43` sources through `PARENTSRC`, so the ported blob code lives here and
//! the sibling crates re-export it.
//!
//! Ported:
//! - `blob`: `D3DCreateBlob` (`create_blob`), `D3DGetBlobPart` (`get_blob_part`),
//!   `D3DStripShader` (`strip_shader`), and the getters `D3DGetInputSignatureBlob`,
//!   `D3DGetOutputSignatureBlob`, `D3DGetInputAndOutputSignatureBlob` and `D3DGetDebugInfo`
//!   (`get_input_signature_blob`, `get_output_signature_blob`,
//!   `get_input_and_output_signature_blob`, `get_debug_info`),
//!   `check_blob_part`, `check_blob_strip`, and the section count, range and argument rules of
//!   `d3dcompiler_get_blob_part`. Wine's NULL out-pointer checks have no counterpart here.
//! - `dxbc`: the DXBC container parser and serialiser of `blob.c`'s `D3DGetBlobPart` and
//!   `D3DStripShader`, with `dxbc_checksum` (re-exported as `dxbc::dxbc_checksum`). The parser
//!   checks the offset table bounds, which vkd3d does not.
//! - `file`: `D3DReadFileToBlob` (`read_file_to_blob`) and `D3DWriteBlobToFile`
//!   (`write_blob_to_file`). The parent does not export them; `d3dcompiler_46` and
//!   `d3dcompiler_47` do.
//! - `lib`: `sm1_version`, the shader version token of `bytecodewriter.c`.
//! - `token`: `d3d9_swizzle`, `d3d9_writemask`, `d3d9_srcmod`, `d3d9_dstmod`,
//!   `d3d9_comparetype`, `d3d9_sampler`, `d3d9_register` and `d3dsp_register`.
//! - `opcode`: `d3d9_opcode`.
//!
//! Stub-only in this crate (the spec exports them, nothing is ported behind them):
//! `DebugSetMute`, `D3DCompressShaders`, `D3DDecompressShaders`, `D3DDisassemble10Effect`,
//! `D3DReturnFailure1`.
//!
//! Not ported:
//! - `D3DCompile`, `D3DCompile2`, `D3DPreprocess` and `D3DReflect`: they need the HLSL compiler
//!   and the reflection state.
//! - `D3DDisassemble`: the disassembler is not ported.
//! - `D3DAssemble`: `asmparser.c`, `asmshader.l` and `asmshader.y`.
//! - `bytecodewriter.c`: the bytecode buffer and writer, and the backend tables.
//! - `compiler.c`, `linker.c`, `reflection.c` and the linker exports (`D3DCreateLinker`,
//!   `D3DCreateFunctionLinkingGraph`, `D3DLoadModule`, `D3DReflectLibrary`).
//! - `utils.c`: the `debug_*` formatters, which only produce trace output.
//! - The CSO fixtures of `tests/`, which are shader bytecode for the disassembler and
//!   reflection, not DXBC containers.
//!
//! Oracle provenance: the ported functions are copied from Wine's `blob.c` and
//! `bytecodewriter.c`, and the enums and macros come from `include/d3d9types.h`,
//! `include/d3dcompiler.h` and `d3dcompiler_private.h`. The token and blob checks are also
//! replayed against an oracle built under `gcc -fsanitize=address,undefined` (not tracked in
//! git, in `target/canon/d3dcompiler_43/`). The `tests/suite` cases take their DXBC fixtures
//! and expected sizes from Wine's `dlls/d3dcompiler_43/tests/blob.c`.

pub mod blob;
pub mod dxbc;
pub mod file;
pub mod opcode;
pub mod token;

mod checksum;
mod hresult;

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;

/// `enum shader_type` from `d3dcompiler_private.h`: `ST_UNKNOWN`, `ST_VERTEX` and `ST_PIXEL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderType {
    Unknown,
    Vertex,
    Pixel,
}

/// The shader version token for `shader_type`. Unknown shader types give 0.
pub fn sm1_version(shader_type: ShaderType, major: u8, minor: u8) -> u32 {
    let version = (u32::from(major) << 8) | u32::from(minor);
    match shader_type {
        ShaderType::Unknown => 0,
        ShaderType::Vertex => 0xfffe_0000 | version,
        ShaderType::Pixel => 0xffff_0000 | version,
    }
}
