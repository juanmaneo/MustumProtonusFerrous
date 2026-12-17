//! Port of the portable logic in Wine's `dlls/apisetschema/apisetschema.spec`: the winebuild parser for
//! `apiset` records (`tools/winebuild/parser.c`), the ApiSetSchema version 6 section writer
//! (`tools/winebuild/spec32.c`), and the ntdll reader of that section (`dlls/ntdll/loader.c`,
//! `dlls/ntdll/unix/loader.c`, `include/winternl.h`). The DLL has no C sources, so its behaviour comes from
//! those files.
//!
//! Native x86/x64 DLL packaging and Wine-checked startup-map behavior are documented in
//! [`mpf-apisetschema-runtime/PORTING.md`](../../mpf-apisetschema-runtime/PORTING.md).
//! The limitations below apply to this portable API, not the source-defined DLL data.
//!
//! Ported:
//! - `apiset_hash` and `apiset_hash_len`: [`apiset_hash`]
//! - `GetToken` on one spec line: separators, comments, whitespace and backslash escapes
//! - `apiset_add_str`, `add_apiset` and `add_apiset_value`, with the string pool they fill
//! - `parse_spec_apiset` and the top-level line loop of `parse_spec`: [`Schema::parse_spec`],
//!   [`Schema::parse_line`] and [`SpecError`]
//! - `output_apiset_section`: [`Schema::section`]
//! - the 672 records of `apisetschema.spec`: [`RECORDS`] and [`apisetschema`]
//! - the header checks of `load_apiset_dll` (version 6, `Size` within the section): [`Namespace::parse`]
//! - `get_apiset_entry` and `get_apiset_target`: [`Namespace::resolve`] and [`LookupError`]
//! - `ApiSetQueryApiSetPresence` and `ApiSetQueryApiSetPresenceEx`: [`Namespace::is_present`],
//!   [`Namespace::presence`] and [`Presence`]
//!
//! Skipped:
//! - Ordinal and `@` declarations, which Wine parses as exports. They are rejected as
//!   [`SpecError::UnknownDirective`]. `apisetschema.spec` has no `@ stub` lines, so the stub model does not apply.
//! - Backslash-newline line continuation. A line is parsed without its newline, so a backslash at the end
//!   of a line ends the token.
//! - Wine's error recovery. winebuild counts errors and keeps parsing, and this port stops at the first error.
//! - The data-only check: `apiset` is only allowed in data-only mode, and the port is always data-only.
//! - The `api-` and `ext-` prefix check. Wine ANDs two `strncmp` tests, so it never rejects a name.
//! - The PE wrapper, the import library (`output_apiset_lib`), and the file mapping and `.apiset` section
//!   lookup of `load_apiset_dll`. [`Namespace::parse`] takes the section bytes.
//! - The ntdll callers `build_import_name` and `find_apiset_dll`: trailing-space trimming, the `.dll`
//!   default, the 256-character buffer and the system directory prefix.
//! - The missing-map case. Wine returns "not present" when the PEB has no map; here there is always a map.
//! - Non-ASCII case folding. Wine's `wcsnicmp` uses its Unicode `towupper` table, and this port folds
//!   `a`-`z` only. Every name in `apisetschema.spec` is ASCII.
//! - Wine reads offsets unchecked; this port rejects offsets outside `Size` as [`LookupError::Malformed`].

mod hash;
mod lookup;
mod namespace;
mod pool;
mod records;
mod schema;
mod section;
mod tokens;

pub use hash::apiset_hash;
pub use lookup::{LookupError, Presence};
pub use namespace::{Namespace, NamespaceError};
pub use records::{apisetschema, RECORDS};
pub use schema::{Entry, Schema, SpecError, Value};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
