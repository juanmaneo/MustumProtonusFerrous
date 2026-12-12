/// `MODULE` from `dlls/d3dx11_42/Makefile.in`.
pub const MODULE_NAME: &str = "d3dx11_42.dll";

/// `IMPORTLIB` from `dlls/d3dx11_42/Makefile.in`.
pub const IMPORT_LIB: &str = "d3dx11_42";

/// `IMPORTS` from `dlls/d3dx11_42/Makefile.in`, in order.
pub const IMPORTS: [&str; 2] = ["d3dcompiler", "d3dx11"];

/// `SOURCES` from `dlls/d3dx11_42/Makefile.in`.
pub const SOURCES: [&str; 1] = ["d3dx11_42_main.c"];

/// `EXTRADEFS` from `dlls/d3dx11_42/Makefile.in`.
pub const EXTRA_DEFINES: [&str; 1] = ["-DD3DX11_SDK_VERSION=42"];

/// `VER_FILEDESCRIPTION_STR` from `dlls/d3dx11_42/Makefile.in`.
pub const FILE_DESCRIPTION: &str = "Wine D3DX11";

/// `VER_PRODUCTVERSION` from `dlls/d3dx11_42/Makefile.in`.
pub const PRODUCT_VERSION: [u16; 4] = [9, 27, 952, 3022];

/// `dlls/d3dx11_42/d3dx11_42.spec` is implicitly included by winebuild.
pub const SPEC_FILE: &str = "d3dx11_42.spec";
