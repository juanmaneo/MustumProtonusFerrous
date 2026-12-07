//! Portable behavior from Wine's `dlls/atl/registrar.c`, `atl.c`, and `atl30.c`.
//! This is a partial, safe Rust model, not an ABI-compatible ATL DLL.
//!
//! Ported:
//! - `get_word`: the script tokenizer, with `'...'` quoting, `''` escapes and the
//!   single-character words `{`, `}` and `=` (`script.rs`)
//! - `do_preprocess`: `%NAME%` and `%%` expansion, newest replacement first (`preprocess.rs`):
//!   [`Registrar::add_replacement`], [`Registrar::clear_replacements`]
//! - `do_process_root_key`, `do_process_key`: root lookup, the `NoRemove`, `ForceRemove`,
//!   `val` and `Delete` keywords, typed values and nested blocks, for both the register
//!   and unregister passes (`walk.rs`, `registry.rs`)
//! - `string_register`: [`Registrar::string_register`], including the unregister pass that
//!   runs after a failed register
//! - `HRESULT_FROM_WIN32`: [`Error::hresult`]
//! - The `d` value's `wcstoul(s, NULL, 10)` and the `b` value's hex decoding (`codec.rs`)
//! - The arithmetic of `AtlHiMetricToPixel` and `AtlPixelToHiMetric` from `atl.c`, with the
//!   screen DPI passed in by the caller (`metric.rs`)
//! - `AtlInternalQueryInterface` table dispatch, with opaque object identities and offsets
//!   instead of pointer arithmetic or implicit AddRef (`interface_map.rs`).
//! - ATL 3.0 module size checks, object-main startup, term callbacks and per-thread window
//!   creation records (`module.rs`), plus `AtlGetVersion` (0x0300).
//! - `AtlRegisterClassCategoriesHelper` dispatch, failure propagation and registry cleanup;
//!   a [`CategoryManager`] backend supplies activation/caching and ICatRegister calls.
//! - `AtlModuleRegisterServer` and `AtlModuleRegisterTypeLib` as [`Module::register_server`]
//!   and [`Module::register_type_lib`], driven through a [`ServerHost`] backend.
//! - Wine's stub results for `AtlModuleUnregisterServer`, `AtlModuleUnregisterServerEx` and
//!   `AtlModuleRevokeClassObjects` ([`Module::unregister_server`] and the others).
//!
//! Skipped:
//! - `IRegistrar` COM vtable, `QueryInterface`, `AddRef`, `Release`: COM plumbing.
//! - `resource_register`, `file_register` and their `IRegistrar` methods: `LoadLibraryExW`,
//!   `FindResourceW`, `CreateFileW`.
//! - The `Reg*W` calls: the caller supplies them through [`Registry`].
//! - `strbuf` and its `malloc`/`realloc` calls: `Vec` replaces them.
//! - Class-object registration and class-factory caching (`AtlModuleGetClassObject`,
//!   `AtlModuleRegisterClassObjects`): they need COM class factories.
//! - Resource and file registration (`AtlModuleUpdateRegistryFromResource*`) and window-class
//!   registration (`AtlModuleRegisterWndClassInfo*`): they need resource and window APIs.
//! - Connection-point advise/unadvise, COM pointer assignment, object source-interface
//!   discovery, target DC creation and the message wait loop (`atl.c`).
//! - ActiveX hosting, controls and dialogs (`atl_ax.c`), and DLL entry points.
//! - Module instance/heap handles, critical-section initialization and native COM ABI.
//!
//! Not implemented because Wine itself stubs them: marshaling helpers, persistence helpers,
//! `AtlSetErrorInfo`, `AtlDevModeW2A`, and `AtlModuleUnRegisterTypeLib`. Later-version functions
//! under `_ATL_VER > _ATL_VER_30` are not part of this DLL's Makefile configuration.
//!
//! Deviations from the C code:
//! - An unclosed block is an `Exception`. The C loop spins forever at the end of input.
//! - Whitespace and case folding are ASCII-only, not locale-aware.
//! - Empty interface maps return E_NOINTERFACE even for IUnknown; no out-of-bounds access.
//! - Termination consumes the callback list instead of leaving Wine's dangling pointer.
//! - Window-data extraction distinguishes a stored null identity (`Some(0)`) from no record.

mod categories;
mod codec;
mod error;
mod guid;
mod interface_map;
mod metric;
mod module;
mod preprocess;
mod registry;
mod roots;
mod script;
mod text;
mod walk;

pub use categories::{register_class_categories, CategoryKind, CategoryManager, CategoryMapEntry};
pub use error::Error;
pub use guid::{Guid, IID_IUNKNOWN};
pub use interface_map::{internal_query_interface, Creator, IntMapEntry, Resolved, Target};
pub use metric::{hi_metric_to_pixel, pixel_to_hi_metric, Size};
pub use module::{atl_version, Module, ObjectMain, ObjectMapEntry, ServerHost, TermFunc};
pub use registry::{Registry, Value};
pub use roots::RootKey;

use preprocess::Replacement;

/// `ATLRegistrar`: the replacement list that `%NAME%` expands through.
#[derive(Default)]
pub struct Registrar {
    replacements: Vec<Replacement>,
}

impl Registrar {
    /// `Registrar_AddReplacement`. The key and the item are cut at their first NUL.
    pub fn add_replacement(&mut self, key: &[u16], item: &[u16]) {
        self.replacements.push(Replacement {
            key: text::until_nul(key).to_vec(),
            item: text::until_nul(item).to_vec(),
        });
    }

    /// `Registrar_ClearReplacements`.
    pub fn clear_replacements(&mut self) {
        self.replacements.clear();
    }

    /// `string_register`: runs the script in `data` as a register pass, or as an unregister
    /// pass when `register` is false. A failed register pass is followed by an unregister
    /// pass, whose result is ignored.
    pub fn string_register<R: Registry>(
        &self,
        reg: &mut R,
        data: &[u16],
        register: bool,
    ) -> Result<(), Error> {
        let script = preprocess::preprocess(text::until_nul(data), &self.replacements)?;
        let result = walk::process_root_keys(reg, &script, register);
        if register && result.is_err() {
            // Wine runs this cleanup and ignores its result, so the register error is reported.
            let _ = walk::process_root_keys(reg, &script, false);
        }
        result
    }
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod category_checks;
#[cfg(test)]
mod interface_map_checks;
#[cfg(test)]
mod module_checks;
