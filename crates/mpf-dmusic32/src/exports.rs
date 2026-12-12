//! Safe metadata model of Wine 11.22's `dmusic32.spec` and `Makefile.in`.
//!
//! This describes the PE module's declared exports and version-resource inputs;
//! it does not create a native DLL or provide a Windows calling-convention shim.

/// Calling convention declared for the `dmusic32` exports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallingConvention {
    Stdcall,
}

/// One named export declared by Wine's `dmusic32.spec`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub implementation_name: &'static str,
    pub argument_count: u8,
    pub calling_convention: CallingConvention,
}

/// Export declarations in Wine's `dlls/dmusic32/dmusic32.spec`.
pub const EXPORTS: [Export; 2] = [
    Export {
        ordinal: 1,
        name: "CreateCDirectMusicEmulatePort",
        implementation_name: "DMUSIC32_CreateCDirectMusicEmulatePort",
        argument_count: 3,
        calling_convention: CallingConvention::Stdcall,
    },
    Export {
        ordinal: 2,
        name: "EnumLegacyDevices",
        implementation_name: "DMUSIC32_EnumLegacyDevices",
        argument_count: 2,
        calling_convention: CallingConvention::Stdcall,
    },
];

/// Module name declared by Wine's `dlls/dmusic32/Makefile.in`.
pub const MODULE_NAME: &str = "dmusic32.dll";

/// Imported DLLs declared by Wine's `dlls/dmusic32/Makefile.in`.
pub const IMPORTS: &[&str] = &["uuid"];

/// File description declared by Wine's `dlls/dmusic32/Makefile.in`.
pub const FILE_DESCRIPTION: &str = "Wine DirectMusic Legacy Port";

/// Product version declared by Wine's `dlls/dmusic32/Makefile.in`.
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (5, 3, 0, 900);
