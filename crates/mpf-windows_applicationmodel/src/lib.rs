//! Port of the portable behavior in Wine's `dlls/windows.applicationmodel/` (`main.c`,
//! `package.c`, `designmode.c`) and the `DllCanUnloadNow` export from
//! `windows.applicationmodel.spec` (`libs/winecrt0/dll_canunload.c`).
//!
//! Ported:
//! - Class-name dispatch for `DllGetActivationFactory`, `DllGetClassObject` and
//!   `DllCanUnloadNow`; factory and object interface identification without COM plumbing: [`PackageStatics`], [`DesignModeStatics`],
//!   [`Package`], [`StorageFolder`].
//! - `get_Current` and `get_InstalledLocation` success and NULL-out validation; all
//!   implemented `E_NOTIMPL` stubs (including both DesignMode getters).
//! - The portable part of `storage_item_get_Path`: given a module filename supplied by the
//!   caller, truncate to `MAX_PATH` as `GetModuleFileNameW` does, remove its file spec using
//!   Wine's `PathCchRemoveFileSpec` rules, and create the result's HSTRING value.
//!
//! Skipped:
//! - COM vtables/ABI/reference counts, allocation failure, OS module lookup, threads, and registry/WinRT
//!   registration. `tests/model.c`'s deployment and package-manager tests exercise other DLLs.
//! - The `IStorageFolder` asynchronous filesystem operations: Wine only returns `E_NOTIMPL`.
//!
//! Divergences from C:
//! - An input `&[u16]` stands in for an HSTRING or a NUL-terminated wide string, and
//!   `Option<&mut Option<T>>` for an out pointer. The outer `None` means NULL; the inner
//!   `None` is the NULL HSTRING or an unassigned object. No OOM path is represented.
//! - `get_Path` takes the full main-module filename (or a Win32 error) instead of calling
//!   the OS. Embedded NUL ends the name. Safe slices and owned values replace C buffers and
//!   allocations. The `MAX_PATH` truncation follows the reference loader's normal path.
//! - Objects are stateless Rust values, not COM identities. Stub APIs omit the unused
//!   C arguments and return only `E_NOTIMPL`, never a fabricated property value.
//! - Drive letters and volume GUID digits are ASCII-only; out-of-range C ctype table
//!   accesses for non-ASCII input are safely rejected instead.

#![forbid(unsafe_code)]

/// Generate the uniform `FIXME` stubs, each of which returns `E_NOTIMPL` without
/// changing an output value in Wine.
macro_rules! not_implemented {
    ($(#[$doc:meta] $name:ident;)*) => {
        $(#[$doc] pub fn $name(&self) -> crate::Hresult { crate::E_NOTIMPL })*
    };
}

mod com;
mod designmode;
mod package;
mod path;

pub use com::*;
pub use designmode::DesignModeStatics;
pub use package::{Package, PackageStatics, StorageFolder};
pub use path::{
    module_file_name_buffer, path_cch_remove_file_spec, path_cch_skip_root, storage_item_path,
    windows_create_string, MAX_PATH,
};
pub const MODULE: &str = "windows.applicationmodel.dll";
pub const IMPORTS: &str = "combase kernelbase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 4;
/// Wine's default `winecrt0` implementation for the export in
/// `windows.applicationmodel.spec`.
#[must_use]
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

/// `DllGetClassObject` in `main.c` always returns `CLASS_E_CLASSNOTAVAILABLE`.
#[must_use]
pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// A factory returned by `DllGetActivationFactory`. The C function sets `*factory = NULL`
/// before testing names. These tags replace its singleton pointers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    Package,
    DesignMode,
}

/// `DllGetActivationFactory`: compares the HSTRING raw buffer by `wcscmp` (ordinal,
/// case-sensitive, stopping at the first NUL). `None` for `class_id` represents a NULL
/// HSTRING, whose raw buffer is empty. `factory` is always reset before lookup.
pub fn dll_get_activation_factory(
    class_id: Option<&[u16]>,
    factory: &mut Option<ActivationFactory>,
) -> Hresult {
    *factory = None;
    let class_id = class_id.unwrap_or(&[]);
    let found = if wide_eq(class_id, "Windows.ApplicationModel.Package") {
        Some(ActivationFactory::Package)
    } else if wide_eq(class_id, "Windows.ApplicationModel.DesignMode") {
        Some(ActivationFactory::DesignMode)
    } else {
        None
    };
    *factory = found;
    if found.is_some() {
        S_OK
    } else {
        CLASS_E_CLASSNOTAVAILABLE
    }
}

fn wide_eq(buffer: &[u16], expected: &str) -> bool {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    buffer[..end].iter().copied().eq(expected.encode_utf16())
}

#[cfg(test)]
mod edge_checks;
