/// How `dlls/d3dcompiler_46/d3dcompiler_46.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall`: implemented by the shared source in `PARENT_SOURCE`.
    Stdcall,
    /// `@ stdcall -private`: implemented by the shared source, but not in the public export table.
    Private,
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
}

/// Relative source directory from the `d3dcompiler_46` Wine directory, from its `Makefile.in`.
pub const PARENT_SOURCE: &str = "../d3dcompiler_43";

/// `-DD3D_COMPILER_VERSION=46` from `dlls/d3dcompiler_46/Makefile.in`.
pub const D3D_COMPILER_VERSION: u32 = 46;

/// The parent-source implementation compiled into this DLL for version 46.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParentImplementation {
    /// The `PARENTSRC` path from the DLL's Wine `Makefile.in`.
    pub source: &'static str,
    /// C implementation symbol in the parent source tree.
    pub symbol: &'static str,
    /// `D3D_COMPILER_VERSION` used when compiling that source for this DLL.
    pub compiler_version: u32,
}

/// The `d3dcompiler_46.spec` entries in Wine spec order as
/// (export name, kind, parent-source implementation symbol). Stub exports have no parent symbol.
pub const EXPORTS: [(&str, ExportKind, Option<&str>); 25] = [
    ("D3DAssemble", ExportKind::Private, Some("D3DAssemble")),
    ("D3DCompile", ExportKind::Stdcall, Some("D3DCompile")),
    ("D3DCompile2", ExportKind::Stdcall, Some("D3DCompile2")),
    (
        "D3DCompileFromFile",
        ExportKind::Stdcall,
        Some("D3DCompileFromFile"),
    ),
    ("D3DCompressShaders", ExportKind::Stub, None),
    ("D3DCreateBlob", ExportKind::Stdcall, Some("D3DCreateBlob")),
    ("D3DDecompressShaders", ExportKind::Stub, None),
    (
        "D3DDisassemble",
        ExportKind::Stdcall,
        Some("D3DDisassemble"),
    ),
    ("D3DDisassemble10Effect", ExportKind::Stub, None),
    ("D3DDisassemble11Trace", ExportKind::Stub, None),
    ("D3DDisassembleRegion", ExportKind::Stub, None),
    (
        "D3DGetBlobPart",
        ExportKind::Stdcall,
        Some("D3DGetBlobPart"),
    ),
    (
        "D3DGetDebugInfo",
        ExportKind::Stdcall,
        Some("D3DGetDebugInfo"),
    ),
    (
        "D3DGetInputAndOutputSignatureBlob",
        ExportKind::Stdcall,
        Some("D3DGetInputAndOutputSignatureBlob"),
    ),
    (
        "D3DGetInputSignatureBlob",
        ExportKind::Stdcall,
        Some("D3DGetInputSignatureBlob"),
    ),
    (
        "D3DGetOutputSignatureBlob",
        ExportKind::Stdcall,
        Some("D3DGetOutputSignatureBlob"),
    ),
    ("D3DGetTraceInstructionOffsets", ExportKind::Stub, None),
    ("D3DPreprocess", ExportKind::Stdcall, Some("D3DPreprocess")),
    (
        "D3DReadFileToBlob",
        ExportKind::Stdcall,
        Some("D3DReadFileToBlob"),
    ),
    ("D3DReflect", ExportKind::Stdcall, Some("D3DReflect")),
    ("D3DReturnFailure1", ExportKind::Stub, None),
    ("D3DSetBlobPart", ExportKind::Stub, None),
    (
        "D3DStripShader",
        ExportKind::Stdcall,
        Some("D3DStripShader"),
    ),
    (
        "D3DWriteBlobToFile",
        ExportKind::Stdcall,
        Some("D3DWriteBlobToFile"),
    ),
    ("DebugSetMute", ExportKind::Stub, None),
];

fn find(name: &str) -> Option<&'static (&'static str, ExportKind, Option<&'static str>)> {
    EXPORTS.iter().find(|(export, _, _)| *export == name)
}

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    find(name).map(|&(_, kind, _)| kind)
}

/// The parent-source implementation resolved by this DLL's export, or `None` for stubs and
/// names absent from the spec. Parent-source functions are compiled into `d3dcompiler_46.dll`;
/// this is not a runtime forward to a separate `d3dcompiler_43.dll`.
pub fn parent_implementation(name: &str) -> Option<ParentImplementation> {
    let (_, _, symbol) = find(name)?;
    let symbol = (*symbol)?;
    Some(ParentImplementation {
        source: PARENT_SOURCE,
        symbol,
        compiler_version: D3D_COMPILER_VERSION,
    })
}
