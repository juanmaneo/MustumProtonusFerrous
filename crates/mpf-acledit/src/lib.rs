//! Port of the portable logic in Wine's `dlls/acledit/main.c`.
//!
//! `acledit.dll` defines one function, `FMExtensionProcW`, and six `stub`
//! exports in `acledit.spec`. It defines no `DllMain`, so the default body from
//! `libs/winecrt0/dll_main.c` is linked in. The spec stubs jump to
//! `__wine_spec_unimplemented_stub` from `libs/winecrt0/stub.c`.
//!
//! Ported:
//! - `FMExtensionProcW` (`main.c`): [`fm_extension_proc_w`], which always returns 0.
//! - Default `DllMain` (`libs/winecrt0/dll_main.c`): [`dll_main`], which returns
//!   TRUE for every reason and disables thread library calls on attach.
//! - Stub model (modelled, not ported): [`unimplemented_stub`], [`export_stub`],
//!   and [`export_stub_by_ordinal`]. The stub never returns. It raises
//!   `EXCEPTION_WINE_STUB` with the module and function names as arguments, so
//!   the port returns that exception. Ordinal lookup follows `acledit.spec`.
//!
//! - The full `acledit.spec` table (`spec` module): [`SPEC_ENTRIES`] with kinds,
//!   ordinals and the private `DllMain`, plus [`call_export_by_ordinal`] dispatch.
//!
//! Skipped:
//! - The `FIXME` trace in `FMExtensionProcW`: logging, no return value.
//! - `DisableThreadLibraryCalls` itself: an OS call. Only the decision to call it
//!   is modelled. The `inst` and `reserved` arguments of `DllMain` are unused.
//! - `RaiseException` and SEH: the port returns the exception instead of raising it.

mod spec;

pub use spec::{
    call_export_by_ordinal, export_ordinal, spec_entry_by_name, spec_entry_by_ordinal, ExportCall,
    SpecEntry, SpecError, SpecKind, SPEC_ENTRIES,
};

/// A declared export target in `acledit.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    /// Implemented by the DLL's `FMExtensionProcW` entry point.
    Local,
    /// Declared as a Wine `stub` export.
    Stub,
}

/// The six `stub` declarations in `acledit.spec`.
pub const STUB_EXPORT_NAMES: [&str; 6] = STUB_EXPORTS;

/// Resolves a public export name using `acledit.spec`.
///
/// Returns `None` for names not declared as public exports; the private `DllMain`
/// declaration is intentionally excluded.
#[must_use]
pub fn resolve_export_target(name: &str) -> Option<ExportTarget> {
    if name == "FMExtensionProcW" {
        return Some(ExportTarget::Local);
    }
    if STUB_EXPORT_NAMES.contains(&name) {
        return Some(ExportTarget::Stub);
    }
    None
}

/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;
/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;
/// Module name passed to the stub. `winebuild` turns `acledit.spec` into `acledit`
/// and appends `.dll`, because the name has no dot.
pub const MODULE_FILE_NAME: &str = "acledit.dll";

/// The `stub` exports of `acledit.spec`, in ordinal order.
pub const STUB_EXPORTS: [&str; 6] = [
    "EditAuditInfo",
    "EditOwnerInfo",
    "EditPermissionInfo",
    "SedDiscretionaryAclEditor",
    "SedSystemAclEditor",
    "SedTakeOwnership",
];

/// Ordinals for [`STUB_EXPORTS`], from `dlls/acledit/acledit.spec`.
pub const STUB_EXPORT_ORDINALS: [u16; 6] = [1, 2, 3, 6, 7, 8];

/// The exception raised by `__wine_spec_unimplemented_stub`: code, flags, and the
/// two `ExceptionInformation` strings (module name and function name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub module: &'a str,
    pub function: &'a str,
}

/// `__wine_spec_unimplemented_stub`. The C version loops on `RaiseException` and
/// never returns, so this returns the exception it raises.
pub fn unimplemented_stub<'a>(module: &'a str, function: &'a str) -> StubException<'a> {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        module,
        function,
    }
}

/// The spec-file `stub` export `function` of `acledit.dll`.
pub fn export_stub(function: &str) -> StubException<'_> {
    unimplemented_stub(MODULE_FILE_NAME, function)
}

/// Resolves a spec ordinal to its unimplemented-export exception.
///
/// Returns `None` for ordinals that are not `stub` exports, including ordinal 4
/// (`FMExtensionProcW`) and ordinal 5 (`DllMain`) in `acledit.spec`.
pub fn export_stub_by_ordinal(ordinal: u16) -> Option<StubException<'static>> {
    let index = STUB_EXPORT_ORDINALS
        .iter()
        .position(|&stub_ordinal| stub_ordinal == ordinal)?;
    Some(export_stub(STUB_EXPORTS[index]))
}

/// Observable effects of one call to the default `DllMain`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllMainOutcome {
    /// The `BOOL` return value.
    pub ret: bool,
    /// Whether `DisableThreadLibraryCalls` is called.
    pub disable_thread_library_calls: bool,
}

/// Default `DllMain`: returns TRUE for every reason and calls
/// `DisableThreadLibraryCalls` only on `DLL_PROCESS_ATTACH`.
pub fn dll_main(reason: u32) -> DllMainOutcome {
    DllMainOutcome {
        ret: true,
        disable_thread_library_calls: reason == DLL_PROCESS_ATTACH,
    }
}

/// `FMExtensionProcW`. The C body only traces with `FIXME` and returns 0.
pub fn fm_extension_proc_w(_hwnd: usize, _event: usize, _lparam: isize) -> i32 {
    0
}

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
