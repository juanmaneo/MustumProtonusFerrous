//! Port of the portable logic in Wine's `dlls/d3d8thk/d3d8thk.spec` and `dlls/d3d8thk/Makefile.in`.
//!
//! The reference has no C, IDL, RC or TLB sources, and all 56 entries in `d3d8thk.spec` are
//! unconditional `@ stub` exports. The port models their names, implicit ordinals, and the exception
//! records raised by Wine's unimplemented-stub handler.
//!
//! Ported:
//! - `d3d8thk.spec` export table: [`EXPORTS`], name lookup via [`export_stub`], and ordinal lookup
//!   via [`export_ordinal`], [`export_name_by_ordinal`] and [`export_stub_by_ordinal`]
//! - `__wine_spec_unimplemented_stub` and the record it raises: [`wine_spec_unimplemented_stub`],
//!   [`StubException`], [`EXCEPTION_WINE_STUB`] and [`EXCEPTION_NONCONTINUABLE`]
//! - One snake_case helper per export, such as [`os_thunk_d3d_context_create`], which calls
//!   [`wine_spec_unimplemented_stub`] with `d3d8thk.dll` and the export name
//!
//! Skipped:
//! - The `OsThunk*` bodies: the reference defines none, so there is no logic to port
//! - The ordinal form of the `function` parameter, which winebuild uses for exports without a
//!   name. Every `d3d8thk.spec` export is named, so the port takes only names
//! - `VER_FILEDESCRIPTION_STR` and `VER_PRODUCTVERSION` in `Makefile.in`: resource metadata for
//!   the build, not runtime behaviour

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
