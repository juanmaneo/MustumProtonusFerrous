//! Port of the portable logic in Wine's `dlls/xpsprint/xpsprint.spec` and `dlls/xpsprint/Makefile.in`.
//!
//! `dlls/xpsprint` has no `.c` source, and every export in `xpsprint.spec` is `stub`. This crate
//! completely models that spec-level contract: the five exports, their Winebuild ordinals, and the
//! exception record raised by every stub, along with the DLL build settings. It does not model XPS
//! print job behavior, because Wine does not implement any.
//!
//! Ported:
//! - `xpsprint.spec` export table with the ordinals `winebuild` assigns: [`EXPORTS`], [`SpecExport`]
//! - lookups by name and by ordinal: [`resolve_export`], [`resolve_ordinal`]
//! - the record that `__wine_spec_unimplemented_stub` raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`StubFunction`]
//! - `MODULE`, `FILE_DESCRIPTION`, `PRODUCT_VERSION` and `EXTRA_DLL_FLAGS` from `Makefile.in`
//!
//! Portable-model boundaries:
//! - The `for (;;)` loop in `__wine_spec_unimplemented_stub`: the port returns the record instead
//!   of raising a non-continuable exception and looping forever.
//! - The architecture-specific assembly `winebuild` generates for each stub and actual DLL loading.
//!   The supplied live oracle verifies the x86-64 PE32+ build; other architectures are not covered.

mod exports;
mod stub;

pub use exports::{resolve_export, resolve_ordinal, SpecExport, EXPORTS};
pub use stub::{
    wine_spec_unimplemented_stub, StubException, StubFunction, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};

/// The DLL module name from `MODULE` in `dlls/xpsprint/Makefile.in`, which `winebuild` passes to stubs.
pub const MODULE: &str = "xpsprint.dll";

/// `VER_FILEDESCRIPTION_STR` from `dlls/xpsprint/Makefile.in`.
pub const FILE_DESCRIPTION: &str = "Wine XPS Print dll";

/// `VER_PRODUCTVERSION` from `dlls/xpsprint/Makefile.in`.
pub const PRODUCT_VERSION: [u16; 4] = [7, 0, 6002, 18363];

/// `EXTRADLLFLAGS` from `dlls/xpsprint/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--prefer-native"];
