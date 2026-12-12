//! Port of the portable logic in Wine's `dlls/normaliz/normaliz.spec` and of the stack-size rule
//! that `winebuild` applies to stdcall exports (`get_args_size` in `tools/winebuild/utils.c`).
//!
//! `dlls/normaliz` has no C sources, and its `Makefile.in` lists only `normaliz.spec`. Every entry
//! in the spec is a forward to `kernel32`, so the DLL has no code of its own. The spec has no
//! `@ stub` entries, so the `__wine_spec_unimplemented_stub` model used by `mpf-fontsub` does not
//! apply. This crate models the DLL's exports and their Wine build metadata; it does not
//! implement the forwarded functions.
//!
//! Ported:
//! - the five `@ stdcall` forwards: [`EXPORTS`], [`Export`], [`find_export`], [`forward_target`],
//!   [`forward_target_by_ordinal`], [`forwarder`], [`forwarder_by_ordinal`]
//! - ordinals, hints and `name@N` decoration: [`ordinal`], [`hint`], [`decorated_name`],
//!   [`find_export_by_ordinal`]
//! - the i386 stack bytes of each stdcall signature: [`stack_bytes`], [`ArgKind`]
//! - Live Wine 11.22 verification that all five export names and ordinals resolve to their exact
//!   `kernel32` targets (`live_oracle_checks`)
//!
//! Skipped:
//! - The `kernel32` functions that the forwards reach. `kernel32.spec` lists them as `-import`
//!   entries, and they are not part of this DLL.
//! - The `int64`, `int128`, `float` and `double` branches of `get_args_size`. `normaliz.spec` uses
//!   none of these types.
//! - Stack sizes for x86_64 and ARM. `get_abi_name` in `tools/winebuild/utils.c` returns the bare
//!   name on those arches, so there is no stack suffix to compute.
//! - Explicit ordinals, `kill_at`, thiscall/fastcall decoration: the spec uses none.

mod args;
mod exports;

pub use args::{stack_bytes, ArgKind};
pub use exports::{
    decorated_name, find_export, find_export_by_ordinal, forward_target, forward_target_by_ordinal,
    forwarder, forwarder_by_ordinal, hint, ordinal, Export, EXPORTS, ORDINAL_BASE,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod live_oracle_checks;

#[cfg(test)]
mod edge_checks;
