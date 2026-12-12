//! Complete export model from Wine's `d3dx11_42.spec`.

/// Import modules declared by `IMPORTS` in Wine's `dlls/d3dx11_42/Makefile.in`, in order.
pub const IMPORT_MODULES: [&str; 2] = ["d3dcompiler", "d3dx11"];

/// Import-library module used by the spec's `-import` exports.
pub const IMPORT_EXPORT_MODULE: &str = "d3dx11";

/// The `-import` exports from Wine's `d3dx11_42.spec`, in spec order.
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

/// Kind of a spec export: local implementation, import forwarder, or Wine stub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Implementation,
    Import {
        module: &'static str,
        symbol: &'static str,
    },
    Stub,
}

/// One export entry from `d3dx11_42.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    /// Spec parameter tokens in declaration order.
    pub arguments: &'static str,
    /// winebuild marks `@ stub` entries as private in generated `.def` files.
    pub private: bool,
    pub kind: ExportKind,
}

impl Export {
    /// Stack bytes used for i386 stdcall name decoration; every spec argument occupies one DWORD.
    pub fn stack_bytes(self) -> u32 {
        4 * self.arguments.split_whitespace().count() as u32
    }
}

macro_rules! implementation {
    ($ordinal:literal, $name:literal, $arguments:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            arguments: $arguments,
            private: false,
            kind: ExportKind::Implementation,
        }
    };
}

macro_rules! import {
    ($ordinal:literal, $name:literal, $arguments:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            arguments: $arguments,
            private: false,
            kind: ExportKind::Import {
                module: IMPORT_EXPORT_MODULE,
                symbol: $name,
            },
        }
    };
}

macro_rules! stub {
    ($ordinal:literal, $name:literal) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            arguments: "",
            private: true,
            kind: ExportKind::Stub,
        }
    };
}

/// All exports from Wine's spec, in source order.
pub const EXPORTS: [Export; 44] = [
    implementation!(1, "D3DX11CheckVersion", "long long"),
    import!(
        2,
        "D3DX11CompileFromFileA",
        "str ptr ptr str str long long ptr ptr ptr ptr"
    ),
    import!(
        3,
        "D3DX11CompileFromFileW",
        "wstr ptr ptr str str long long ptr ptr ptr ptr"
    ),
    import!(
        4,
        "D3DX11CompileFromMemory",
        "ptr long str ptr ptr str str long long ptr ptr ptr ptr"
    ),
    stub!(5, "D3DX11CompileFromResourceA"),
    stub!(6, "D3DX11CompileFromResourceW"),
    stub!(7, "D3DX11ComputeNormalMap"),
    stub!(8, "D3DX11CreateAsyncCompilerProcessor"),
    import!(9, "D3DX11CreateAsyncFileLoaderA", "str ptr"),
    import!(10, "D3DX11CreateAsyncFileLoaderW", "wstr ptr"),
    import!(11, "D3DX11CreateAsyncMemoryLoader", "ptr long ptr"),
    import!(12, "D3DX11CreateAsyncResourceLoaderA", "long str ptr"),
    import!(13, "D3DX11CreateAsyncResourceLoaderW", "long wstr ptr"),
    stub!(14, "D3DX11CreateAsyncShaderPreprocessProcessor"),
    stub!(15, "D3DX11CreateAsyncShaderResourceViewProcessor"),
    stub!(16, "D3DX11CreateAsyncTextureInfoProcessor"),
    stub!(17, "D3DX11CreateAsyncTextureProcessor"),
    stub!(18, "D3DX11CreateShaderResourceViewFromFileA"),
    stub!(19, "D3DX11CreateShaderResourceViewFromFileW"),
    import!(
        20,
        "D3DX11CreateShaderResourceViewFromMemory",
        "ptr ptr long ptr ptr ptr ptr"
    ),
    stub!(21, "D3DX11CreateShaderResourceViewFromResourceA"),
    stub!(22, "D3DX11CreateShaderResourceViewFromResourceW"),
    import!(
        23,
        "D3DX11CreateTextureFromFileA",
        "ptr str ptr ptr ptr ptr"
    ),
    import!(
        24,
        "D3DX11CreateTextureFromFileW",
        "ptr wstr ptr ptr ptr ptr"
    ),
    import!(
        25,
        "D3DX11CreateTextureFromMemory",
        "ptr ptr long ptr ptr ptr ptr"
    ),
    import!(
        26,
        "D3DX11CreateTextureFromResourceA",
        "ptr long str ptr ptr ptr ptr"
    ),
    import!(
        27,
        "D3DX11CreateTextureFromResourceW",
        "ptr long wstr ptr ptr ptr ptr"
    ),
    stub!(28, "D3DX11CreateThreadPump"),
    import!(29, "D3DX11FilterTexture", "ptr ptr long long"),
    import!(30, "D3DX11GetImageInfoFromFileA", "str ptr ptr ptr"),
    import!(31, "D3DX11GetImageInfoFromFileW", "wstr ptr ptr ptr"),
    import!(32, "D3DX11GetImageInfoFromMemory", "ptr long ptr ptr ptr"),
    import!(
        33,
        "D3DX11GetImageInfoFromResourceA",
        "long str ptr ptr ptr"
    ),
    import!(
        34,
        "D3DX11GetImageInfoFromResourceW",
        "long wstr ptr ptr ptr"
    ),
    import!(35, "D3DX11LoadTextureFromTexture", "ptr ptr ptr ptr"),
    stub!(36, "D3DX11PreprocessShaderFromFileA"),
    stub!(37, "D3DX11PreprocessShaderFromFileW"),
    stub!(38, "D3DX11PreprocessShaderFromMemory"),
    stub!(39, "D3DX11PreprocessShaderFromResourceA"),
    stub!(40, "D3DX11PreprocessShaderFromResourceW"),
    stub!(41, "D3DX11SHProjectCubeMap"),
    import!(42, "D3DX11SaveTextureToFileA", "ptr ptr long str"),
    import!(43, "D3DX11SaveTextureToFileW", "ptr ptr long wstr"),
    import!(44, "D3DX11SaveTextureToMemory", "ptr ptr long ptr long"),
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
/// Wine's `-import` entries retain their export name when imported via the `d3dx11` import library.
/// Local exports, stubs and unknown names do not have an import target.
pub fn resolve_export(name: &str) -> Option<ExportTarget> {
    EXPORTS
        .iter()
        .find(|export| export.name == name)
        .and_then(|export| match export.kind {
            ExportKind::Import { module, symbol } => Some(ExportTarget { module, symbol }),
            ExportKind::Implementation | ExportKind::Stub => None,
        })
}
