//! Import-backed export targets from Wine's `d3dx11_42.spec` and `Makefile.in`.

/// Import modules declared by `IMPORTS` in Wine's `dlls/d3dx11_42/Makefile.in`, in order.
pub const IMPORT_MODULES: [&str; 2] = ["d3dcompiler", "d3dx11"];

/// Import-library module used by the `-import` exports in this DLL.
///
/// `Makefile.in` lists `d3dx11` in `IMPORTS`; that import library is produced
/// for the `d3dx11_43` implementation DLL.
pub const IMPORT_EXPORT_MODULE: &str = "d3dx11";

/// The `-import` exports from Wine's `dlls/d3dx11_42/d3dx11_42.spec`, in spec order.
pub const IMPORT_EXPORTS: [&str; 24] = [
    "D3DX11CompileFromFileA",
    "D3DX11CompileFromFileW",
    "D3DX11CompileFromMemory",
    "D3DX11CreateAsyncFileLoaderA",
    "D3DX11CreateAsyncFileLoaderW",
    "D3DX11CreateAsyncMemoryLoader",
    "D3DX11CreateAsyncResourceLoaderA",
    "D3DX11CreateAsyncResourceLoaderW",
    "D3DX11CreateShaderResourceViewFromMemory",
    "D3DX11CreateTextureFromFileA",
    "D3DX11CreateTextureFromFileW",
    "D3DX11CreateTextureFromMemory",
    "D3DX11CreateTextureFromResourceA",
    "D3DX11CreateTextureFromResourceW",
    "D3DX11FilterTexture",
    "D3DX11GetImageInfoFromFileA",
    "D3DX11GetImageInfoFromFileW",
    "D3DX11GetImageInfoFromMemory",
    "D3DX11GetImageInfoFromResourceA",
    "D3DX11GetImageInfoFromResourceW",
    "D3DX11LoadTextureFromTexture",
    "D3DX11SaveTextureToFileA",
    "D3DX11SaveTextureToFileW",
    "D3DX11SaveTextureToMemory",
];

/// The target for an import-backed export in `d3dx11_42.dll`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportTarget {
    /// Module from the Wine import-library mapping.
    pub module: &'static str,
    /// The symbol name in the target module.
    pub symbol: &'static str,
}

/// Resolves an import-backed export name to its target module and symbol.
///
/// Wine's `-import` entries retain their export name when imported via the
/// `d3dx11` import library. Local exports, `@ stub` exports, and unknown names
/// do not have an import target and return `None`.
pub fn resolve_export(name: &str) -> Option<ExportTarget> {
    IMPORT_EXPORTS
        .iter()
        .copied()
        .find(|&export_name| export_name == name)
        .map(|symbol| ExportTarget {
            module: IMPORT_EXPORT_MODULE,
            symbol,
        })
}
