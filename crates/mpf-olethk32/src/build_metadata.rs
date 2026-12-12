/// `MODULE` from `dlls/olethk32/Makefile.in`.
pub const MODULE_NAME: &str = "olethk32.dll";

/// `ENABLE_ARCHS` from `dlls/olethk32/Makefile.in`.
pub const ENABLE_ARCHS: [&str; 1] = ["i386"];

/// `EXTRADLLFLAGS` from `dlls/olethk32/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--prefer-native"];

/// `VER_PRODUCTVERSION` from `dlls/olethk32/Makefile.in`.
pub const VER_PRODUCTVERSION: [u16; 4] = [5, 1, 2600, 0];
