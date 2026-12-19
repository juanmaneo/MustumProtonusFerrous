//! Portable model of Wine 11.22's `dlls/d3d8thk/{d3d8thk.spec,Makefile.in}`,
//! pinned at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! There is no module C implementation, logger or Direct3D thunk backend. Although there is
//! no module `.rc`, the Makefile/common.ver generate a version resource. The default BOOL
//! entry comes from `libs/winecrt0/dll_main.c`; the shared raising helper comes from
//! `libs/winecrt0/stub.c`, which retries imported `RaiseException` if it returns.
//! This model returns records rather than raising native exceptions; its constants/records
//! are not native ABI, entry, resource, SEH or loader proof. See the
//! [native runtime and builder contract](../../mpf-d3d8thk-runtime/PORTING.md).
//!
//! Ported:
//! - `d3d8thk.spec` export table: [`EXPORTS`], name lookup via [`export_stub`], and ordinal lookup
//!   via [`export_ordinal`], [`export_name_by_ordinal`] and [`export_stub_by_ordinal`]
//! - `__wine_spec_unimplemented_stub` and the record it raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`] and [`EXCEPTION_NONCONTINUABLE`]
//! - One snake_case helper per export, such as [`os_thunk_d3d_context_create`], which calls
//!   [`wine_spec_unimplemented_stub`] with `d3d8thk.dll` and the export name
//!
//! Not implemented by the pinned source:
//! - Functional Direct3D/DirectDraw thunks: all 56 `OsThunk*` exports are stubs
//!
//! Portable-model omissions (not native-runtime omissions):
//! - Native ABI/SEH and the `ExceptionAddress` field, whose address belongs to the loaded binary.
//! - The distinct default DLL entry and generated version resource; see the native contract above.
//! - The `ExceptionInformation` entries past the first two, which the C body never sets.
//! - The `for (;;)` RaiseException retry loop: this model returns the record instead.

mod exports;
mod stub;

pub use exports::{
    export_name_by_ordinal, export_ordinal, export_stub, export_stub_by_ordinal, EXPORTS,
    EXPORT_ORDINAL_BASE,
};
pub use stub::*;

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
