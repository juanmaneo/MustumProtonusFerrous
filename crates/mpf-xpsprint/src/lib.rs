//! Portable model of Wine 11.22's `dlls/xpsprint/{xpsprint.spec,Makefile.in}`,
//! pinned at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! There is no module C implementation, logger or XPS print backend. Although there is
//! no module `.rc`, the Makefile/common.ver generate a version resource. The default BOOL
//! entry comes from `libs/winecrt0/dll_main.c`; the shared raising helper comes from
//! `libs/winecrt0/stub.c`, which retries imported `RaiseException` if it returns.
//! This model returns records rather than raising native exceptions; its constants/records
//! are not native ABI, entry, resource, SEH or loader proof. See the
//! [native runtime and builder contract](../../mpf-xpsprint-runtime/PORTING.md).
//!
//! Ported:
//! - `xpsprint.spec` export table with the ordinals `winebuild` assigns: [`EXPORTS`], [`SpecExport`]
//! - lookups by name and by ordinal: [`resolve_export`], [`resolve_ordinal`]
//! - a model of the `__wine_spec_unimplemented_stub` payload: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`StubFunction`]
//! - `MODULE`, `FILE_DESCRIPTION`, `PRODUCT_VERSION` and `EXTRA_DLL_FLAGS` from `Makefile.in`
//!
//! Not implemented by the pinned source:
//! - Functional XPS print jobs, including both `StartXpsPrintJob` exports and exported `DllMain`:
//!   all five exports are stubs.
//!
//! Portable-model omissions (not native-runtime omissions):
//! - Native ABI/SEH and the `ExceptionAddress` field, whose address belongs to the loaded binary.
//! - The distinct default DLL entry and generated version resource; see the native contract above.
//! - The `ExceptionInformation` entries past the first two, which the C body never sets.
//! - The `for (;;)` RaiseException retry loop: this model returns the record instead.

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
