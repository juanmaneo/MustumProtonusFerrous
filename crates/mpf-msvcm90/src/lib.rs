//! Source-grounded subset of Wine's `dlls/msvcm90/msvcm90.spec` and its `PARENTSRC`,
//! `dlls/msvcm80/msvcm_main.c`.
//!
//! Ported:
//! - The 10 non-stub `cdecl` exports of `msvcm90.spec` as the [`EXPORTS`] table, including the
//!   `-arch=win32` / `-arch=win64` restriction of each entry and its argument count.
//! - [`lookup`]: resolving an exported symbol for a target architecture, following the spec's
//!   `-arch=` filtering (an unrestricted entry is available on both architectures).
//! - The six C bodies in `msvcm_main.c`. Each one only emits `FIXME("stub\n")` and has no other
//!   effect, so they are modelled as functions that accept their arguments and do nothing.
//!
//! Skipped:
//! - The 171 `stub` exports (see [`STUB_EXPORT_COUNT`]): the spec declares them but the source
//!   provides no implementation, so they are not modelled.
//! - The `FIXME` / `WINE_DEFAULT_DEBUG_CHANNEL` trace output, which is diagnostic logging only.
//! - Ordinal numbers: the spec uses automatic `@` ordinals, so no ordinal data is recorded.
//! - Calling-convention and pointer-marshalling details: the functions take opaque pointers and
//!   never dereference them, matching the C bodies that ignore their arguments.

use core::ffi::c_void;

/// Number of entries in `msvcm90.spec` (`@` lines), including stubs.
pub const TOTAL_EXPORT_COUNT: usize = 181;
/// Number of spec entries marked `stub`; these are omitted from [`EXPORTS`].
pub const STUB_EXPORT_COUNT: usize = 171;

/// Target architecture selected by the spec's `-arch=` flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    Win32,
    Win64,
}

/// One non-stub export from `msvcm90.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// Decorated symbol name exactly as written in the spec.
    pub symbol: &'static str,
    /// `None` when the spec entry has no `-arch=` restriction.
    pub arch: Option<Arch>,
    /// Number of arguments listed in the spec's parameter list.
    pub arg_count: u8,
    /// C function in `msvcm_main.c` that implements this export.
    pub implementation: &'static str,
}

impl Export {
    /// Whether the export exists in a build for `arch`.
    pub fn is_available_on(&self, arch: Arch) -> bool {
        self.arch.is_none_or(|required| required == arch)
    }
}

/// The non-stub `cdecl` entries of `msvcm90.spec`, in spec order.
pub const EXPORTS: &[Export] = &[
    Export {
        symbol: "?DoDllLanguageSupportValidation@<CrtImplementationDetails>@@YAXXZ",
        arch: None,
        arg_count: 0,
        implementation: "CrtImplementationDetails_DoDllLanguageSupportValidation",
    },
    Export {
        symbol: "?RegisterModuleUninitializer@<CrtImplementationDetails>@@YAXP$AAVEventHandler@System@@@Z",
        arch: Some(Arch::Win32),
        arg_count: 1,
        implementation: "CrtImplementationDetails_RegisterModuleUninitializer",
    },
    Export {
        symbol: "?RegisterModuleUninitializer@<CrtImplementationDetails>@@YAXPE$AAVEventHandler@System@@@Z",
        arch: Some(Arch::Win64),
        arg_count: 1,
        implementation: "CrtImplementationDetails_RegisterModuleUninitializer",
    },
    Export {
        symbol: "?ThrowModuleLoadException@<CrtImplementationDetails>@@YAXP$AAVString@System@@@Z",
        arch: Some(Arch::Win32),
        arg_count: 1,
        implementation: "CrtImplementationDetails_ThrowModuleLoadException",
    },
    Export {
        symbol: "?ThrowModuleLoadException@<CrtImplementationDetails>@@YAXPE$AAVString@System@@@Z",
        arch: Some(Arch::Win64),
        arg_count: 1,
        implementation: "CrtImplementationDetails_ThrowModuleLoadException",
    },
    Export {
        symbol: "?ThrowModuleLoadException@<CrtImplementationDetails>@@YAXP$AAVString@System@@P$AAVException@3@@Z",
        arch: Some(Arch::Win32),
        arg_count: 2,
        implementation: "CrtImplementationDetails_ThrowModuleLoadException_inner",
    },
    Export {
        symbol: "?ThrowModuleLoadException@<CrtImplementationDetails>@@YAXPE$AAVString@System@@PE$AAVException@3@@Z",
        arch: Some(Arch::Win64),
        arg_count: 2,
        implementation: "CrtImplementationDetails_ThrowModuleLoadException_inner",
    },
    Export {
        symbol: "?ThrowNestedModuleLoadException@<CrtImplementationDetails>@@YAXP$AAVException@System@@0@Z",
        arch: Some(Arch::Win32),
        arg_count: 2,
        implementation: "CrtImplementationDetails_ThrowNestedModuleLoadException",
    },
    Export {
        symbol: "?ThrowNestedModuleLoadException@<CrtImplementationDetails>@@YAXPE$AAVException@System@@0@Z",
        arch: Some(Arch::Win64),
        arg_count: 2,
        implementation: "CrtImplementationDetails_ThrowNestedModuleLoadException",
    },
    Export {
        symbol: "__setusermatherr_m",
        arch: None,
        arg_count: 1,
        implementation: "__setusermatherr_m",
    },
];

/// Resolve `symbol` for `arch`, returning the matching export if the build provides it.
pub fn lookup(symbol: &str, arch: Arch) -> Option<&'static Export> {
    EXPORTS
        .iter()
        .find(|export| export.symbol == symbol && export.is_available_on(arch))
}

/// Model `CrtImplementationDetails_DoDllLanguageSupportValidation`, whose body only logs a stub.
pub fn do_dll_language_support_validation() {}

/// Model `CrtImplementationDetails_RegisterModuleUninitializer`; the handler is ignored.
pub fn register_module_uninitializer(_handler: *const c_void) {}

/// Model `CrtImplementationDetails_ThrowModuleLoadException`; the message is ignored.
pub fn throw_module_load_exception(_message: *const c_void) {}

/// Model `CrtImplementationDetails_ThrowModuleLoadException_inner`; both pointers are ignored.
pub fn throw_module_load_exception_inner(_message: *const c_void, _inner: *const c_void) {}

/// Model `CrtImplementationDetails_ThrowNestedModuleLoadException`; both pointers are ignored.
pub fn throw_nested_module_load_exception(_inner: *const c_void, _nested: *const c_void) {}

/// Model `__setusermatherr_m`; the handler is ignored.
pub fn setusermatherr_m(_handler: *const c_void) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_table_matches_spec_counts() {
        assert_eq!(EXPORTS.len(), 10);
        assert_eq!(TOTAL_EXPORT_COUNT - STUB_EXPORT_COUNT, EXPORTS.len());
        assert_eq!(
            EXPORTS
                .iter()
                .filter(|e| e.arch == Some(Arch::Win32))
                .count(),
            4
        );
        assert_eq!(
            EXPORTS
                .iter()
                .filter(|e| e.arch == Some(Arch::Win64))
                .count(),
            4
        );
        assert_eq!(EXPORTS.iter().filter(|e| e.arch.is_none()).count(), 2);
    }

    #[test]
    fn every_export_symbol_is_unique() {
        for (i, a) in EXPORTS.iter().enumerate() {
            for b in &EXPORTS[i + 1..] {
                assert_ne!(a.symbol, b.symbol);
            }
        }
    }

    #[test]
    fn unrestricted_export_is_available_on_both_architectures() {
        let export = lookup("__setusermatherr_m", Arch::Win32).unwrap();
        assert_eq!(export.arg_count, 1);
        assert_eq!(export.implementation, "__setusermatherr_m");
        assert!(lookup("__setusermatherr_m", Arch::Win64).is_some());
        assert!(export.is_available_on(Arch::Win64));
    }

    #[test]
    fn arch_restricted_export_resolves_only_for_its_architecture() {
        let win32 = "?RegisterModuleUninitializer@<CrtImplementationDetails>@@YAXP$AAVEventHandler@System@@@Z";
        let win64 = "?RegisterModuleUninitializer@<CrtImplementationDetails>@@YAXPE$AAVEventHandler@System@@@Z";

        assert_eq!(lookup(win32, Arch::Win32).unwrap().symbol, win32);
        assert_eq!(lookup(win64, Arch::Win64).unwrap().symbol, win64);
        assert!(lookup(win32, Arch::Win64).is_none());
        assert!(lookup(win64, Arch::Win32).is_none());
    }

    #[test]
    fn unrestricted_cdecl_export_is_available_on_both_architectures() {
        let symbol = "?DoDllLanguageSupportValidation@<CrtImplementationDetails>@@YAXXZ";
        let export = lookup(symbol, Arch::Win64).unwrap();

        assert_eq!(export.arg_count, 0);
        assert!(export.is_available_on(Arch::Win32));
    }

    #[test]
    fn restricted_export_reports_availability_only_for_its_arch() {
        let export = EXPORTS[1];

        assert_eq!(export.arch, Some(Arch::Win32));
        assert!(export.is_available_on(Arch::Win32));
        assert!(!export.is_available_on(Arch::Win64));
    }

    #[test]
    fn stub_and_unknown_symbols_are_not_exported() {
        assert!(lookup("?_Atexit@@YAXP6AXXZ@Z", Arch::Win32).is_none());
        assert!(lookup("__setusermatherr", Arch::Win32).is_none());
        assert!(lookup("", Arch::Win64).is_none());
    }

    #[test]
    fn implementations_accept_opaque_pointers_without_effect() {
        let p = core::ptr::null();

        do_dll_language_support_validation();
        register_module_uninitializer(p);
        throw_module_load_exception(p);
        throw_module_load_exception_inner(p, p);
        throw_nested_module_load_exception(p, p);
        setusermatherr_m(p);
    }
}
