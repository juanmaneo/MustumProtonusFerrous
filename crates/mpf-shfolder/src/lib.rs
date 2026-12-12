//! Port of the portable logic in Wine's `dlls/shfolder/shfolder.spec` and the `winebuild` rules that turn it into an export table.
//!
//! `dlls/shfolder` has no C sources and no code of its own. Its spec forwards `SHGetFolderPathA` and
//! `SHGetFolderPathW` to `shell32`; the port models both forwarders, winebuild's `.def` output, and
//! the complete Makefile metadata that controls the data-only DLL and version resource.
//!
//! Ported:
//! - `shfolder.spec` export table and safe forwarder lookups: [`EXPORTS`], [`Export`], [`ArgType`], [`export_by_name`],
//!   [`export_by_ordinal`], [`forwarder_by_name`], [`forwarder_by_ordinal`]
//! - `get_args_size` from `tools/winebuild/utils.c`: [`get_args_size`], with the pointer sizes of [`Cpu`] from `tools/tools.h`
//! - `winebuild --def` output from `output_def_file` in `tools/winebuild/spec32.c`: [`def_line`], [`def_file`]
//! - `Makefile.in` module, import library, data-only flag, version metadata and sources: [`MODULE_NAME`],
//!   [`IMPORT_LIB`], [`EXTRA_DLL_FLAGS`], [`FILE_DESCRIPTION`], [`PRODUCT_VERSION`], [`OLE_SELF_REGISTER`], [`SOURCES`]
//!
//! Skipped:
//! - The forwarded functions. They live in `shell32`, which is not part of this component.
//! - `winebuild`'s `FLAG_FORWARD` test (a `.` in the link name) and its `--data-only` check. Both entries are forwards, so the
//!   port stores the forward string.
//! - Ordinal auto-assignment. The ordinals are the ones `winebuild` printed for this spec.
//! - `@ stub` handling. `shfolder.spec` has no `@ stub` line, so no `__wine_spec_unimplemented_stub` record is ported.
//! - The `ARG_*` types other than `long` and `ptr`, and the `-k` (kill-at) option.
//! - Resource bytes and forwarded shell32 implementations. The live test verifies the runtime forwarders resolve to the shell32 exports.

mod def;
mod exports;

pub use def::{
    def_file, def_line, get_args_size, Cpu, EXTRA_DLL_FLAGS, FILE_DESCRIPTION, IMPORT_LIB,
    MODULE_NAME, OLE_SELF_REGISTER, PRODUCT_VERSION, SOURCES,
};
pub use exports::{
    export_by_name, export_by_ordinal, forwarder_by_name, forwarder_by_ordinal, ArgType, Export,
    EXPORTS,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
