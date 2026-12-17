//! Portable model of Wine 11.22 `dlls/mf3216` and `libs/winecrt0/{dll_main.c,stub.c}`.
//!
//! The separate [native runtime](../../mpf-mf3216-runtime/PORTING.md) implements
//! the x86/x64 entry and raising stubs; its [live oracle](../../mpf-mf3216-runtime/tests/README.md)
//! provides native ABI evidence. This model does not execute those ABI/SEH paths
//! and neither implementation is an EMF-to-WMF converter.
//!
//! `dlls/mf3216` has two inputs. `Makefile.in` sets `MODULE = mf3216.dll` and lists no object
//! files. `mf3216.spec` declares two `stub` exports without explicit ordinals or prototypes. The
//! directory has no `.c` file, so the DLL defines no `DllMain`. `tools/makedep.c` links `winecrt0`
//! into every DLL, which supplies the default `DllMain` from `libs/winecrt0/dll_main.c`. The spec
//! stubs call `__wine_spec_unimplemented_stub` from `libs/winecrt0/stub.c`.
//!
//! Ported:
//! - The module file name from `Makefile.in`: [`MODULE_FILE_NAME`].
//! - The two named stub exports and their generated ordinals: [`NAMED_EXPORTS`] and
//!   [`STUB_EXPORTS`]. Wine's x86 and x86-64 PE export tables both assign ordinals 1 and 2.
//! - Stub model (modelled, not executed): [`unimplemented_stub`], [`export_stub`],
//!   [`export_stub_by_name`], and [`export_stub_by_ordinal`]. Each stub raises
//!   `EXCEPTION_WINE_STUB` as a noncontinuable exception with two parameters (module name and
//!   function name), and does not return. The model returns a description of that behavior.
//! - Default `DllMain` (`libs/winecrt0/dll_main.c`): [`dll_main`]. It returns TRUE for every
//!   reason and disables thread library calls on `DLL_PROCESS_ATTACH`.
//!
//! Skipped:
//! - Function prototypes, argument effects, and ABI-specific stub machine code: the spec has no
//!   prototypes and the directory has no C source. Only the common stub exception behavior is
//!   modelled.
//! - `DisableThreadLibraryCalls` and `RaiseException`/SEH themselves: they are OS/runtime calls;
//!   the port models their observable decision or exception record without making those calls.
//!   This model omits `inst` and `reserved`: Wine ignores `reserved` but passes
//!   `inst` unchanged to `DisableThreadLibraryCalls` on process attach.

/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;
/// Number of `ExceptionInformation` entries passed by `__wine_spec_unimplemented_stub`.
pub const STUB_EXCEPTION_PARAMETER_COUNT: u32 = 2;
/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;
/// Module name from `MODULE = mf3216.dll` in `Makefile.in`.
pub const MODULE_FILE_NAME: &str = "mf3216.dll";

/// A named spec export and its observed PE ordinal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedExport {
    pub name: &'static str,
    pub ordinal: u16,
}

/// Named exports from `mf3216.dll`, with ordinals observed in both x86 and x86-64 PE images.
/// The spec leaves ordinals implicit; Wine's generated export tables assign 1 and 2 here.
pub const NAMED_EXPORTS: [NamedExport; 2] = [
    NamedExport {
        name: "ConvertEmfToWmf",
        ordinal: 1,
    },
    NamedExport {
        name: "Mf3216DllInitialize",
        ordinal: 2,
    },
];

/// The `stub` exports of `mf3216.spec`, in spec order.
pub const STUB_EXPORTS: [&str; 2] = [NAMED_EXPORTS[0].name, NAMED_EXPORTS[1].name];

/// The control flow of `__wine_spec_unimplemented_stub` after raising its exception.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StubControlFlow {
    /// The helper loops around `RaiseException` and does not return.
    RaisesExceptionForever,
}

/// The exception raised by `__wine_spec_unimplemented_stub`: code, flags, parameter count,
/// and the two `ExceptionInformation` strings (module name and function name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'a str,
    pub function: &'a str,
    pub control_flow: StubControlFlow,
}

/// Models `__wine_spec_unimplemented_stub` from `libs/winecrt0/stub.c`.
/// The C version loops on `RaiseException` and never returns; this returns its
/// exception description instead.
pub fn unimplemented_stub<'a>(module: &'a str, function: &'a str) -> StubException<'a> {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: STUB_EXCEPTION_PARAMETER_COUNT,
        module,
        function,
        control_flow: StubControlFlow::RaisesExceptionForever,
    }
}

/// The spec-file `stub` export `function` of `mf3216.dll`.
///
/// This describes the stub's behavior for any supplied function name; use
/// [`export_stub_by_name`] to model resolving a real named export first.
pub fn export_stub(function: &str) -> StubException<'_> {
    unimplemented_stub(MODULE_FILE_NAME, function)
}

/// Resolve a case-sensitive named export and describe its stub behavior, or return `None` if it
/// is not exported by `mf3216.dll`.
pub fn export_stub_by_name(name: &str) -> Option<StubException<'static>> {
    NAMED_EXPORTS
        .iter()
        .find(|export| export.name == name)
        .map(|export| export_stub(export.name))
}

/// Resolve a PE export ordinal and describe its stub behavior, or return `None` if the ordinal is
/// not exported by `mf3216.dll`.
pub fn export_stub_by_ordinal(ordinal: u16) -> Option<StubException<'static>> {
    NAMED_EXPORTS
        .iter()
        .find(|export| export.ordinal == ordinal)
        .map(|export| export_stub(export.name))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_wine_sources() {
        // Values from include/winternl.h, include/winnt.h and Makefile.in.
        assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
        assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
        assert_eq!(DLL_PROCESS_ATTACH, 1);
        assert_eq!(MODULE_FILE_NAME, "mf3216.dll");
    }

    #[test]
    fn stub_exports_are_the_spec_entries_in_order() {
        // mf3216.spec lists exactly these two `@ stub` lines, in this order.
        assert_eq!(STUB_EXPORTS, ["ConvertEmfToWmf", "Mf3216DllInitialize"]);
    }

    #[test]
    fn unimplemented_stub_carries_codes_and_names() {
        let exc = unimplemented_stub("mod.dll", "Func");
        assert_eq!(exc.code, EXCEPTION_WINE_STUB);
        assert_eq!(exc.flags, EXCEPTION_NONCONTINUABLE);
        assert_eq!(exc.number_parameters, STUB_EXCEPTION_PARAMETER_COUNT);
        assert_eq!(exc.module, "mod.dll");
        assert_eq!(exc.function, "Func");
        assert_eq!(exc.control_flow, StubControlFlow::RaisesExceptionForever);
    }

    #[test]
    fn export_stub_names_every_spec_export() {
        for name in STUB_EXPORTS {
            let exc = export_stub(name);
            assert_eq!(exc.code, EXCEPTION_WINE_STUB);
            assert_eq!(exc.flags, EXCEPTION_NONCONTINUABLE);
            assert_eq!(exc.number_parameters, STUB_EXCEPTION_PARAMETER_COUNT);
            assert_eq!(exc.module, MODULE_FILE_NAME);
            assert_eq!(exc.function, name);
            assert_eq!(exc.control_flow, StubControlFlow::RaisesExceptionForever);
        }
    }

    #[test]
    fn named_exports_include_observed_ordinals() {
        assert_eq!(
            NAMED_EXPORTS,
            [
                NamedExport {
                    name: "ConvertEmfToWmf",
                    ordinal: 1,
                },
                NamedExport {
                    name: "Mf3216DllInitialize",
                    ordinal: 2,
                },
            ]
        );
        assert_eq!(STUB_EXPORTS, [NAMED_EXPORTS[0].name, NAMED_EXPORTS[1].name]);
    }

    #[test]
    fn export_resolution_matches_name_and_ordinal() {
        for export in NAMED_EXPORTS {
            let by_name = export_stub_by_name(export.name).unwrap();
            let by_ordinal = export_stub_by_ordinal(export.ordinal).unwrap();
            assert_eq!(by_name, by_ordinal);
            assert_eq!(by_name.function, export.name);
        }
        assert_eq!(export_stub_by_name("convertemftowmf"), None);
        assert_eq!(export_stub_by_name("NotAnExport"), None);
        assert_eq!(export_stub_by_ordinal(0), None);
        assert_eq!(export_stub_by_ordinal(3), None);
    }

    #[test]
    fn export_stub_accepts_any_name() {
        // The model does not check the name against STUB_EXPORTS: the C stub
        // receives whatever name the spec gives it.
        let exc = export_stub("NotInSpec");
        assert_eq!(exc.function, "NotInSpec");
        assert_eq!(exc.module, "mf3216.dll");
        assert_eq!(export_stub("").function, "");
    }

    #[test]
    fn dll_main_attach_disables_thread_library_calls() {
        assert_eq!(
            dll_main(DLL_PROCESS_ATTACH),
            DllMainOutcome {
                ret: true,
                disable_thread_library_calls: true,
            }
        );
    }

    #[test]
    fn dll_main_other_reasons_return_true_without_disabling() {
        // DLL_PROCESS_DETACH (0), DLL_THREAD_ATTACH (2), DLL_THREAD_DETACH (3),
        // and the reason boundaries around DLL_PROCESS_ATTACH and u32::MAX.
        for reason in [0, 2, 3, u32::MAX] {
            assert_eq!(
                dll_main(reason),
                DllMainOutcome {
                    ret: true,
                    disable_thread_library_calls: false,
                }
            );
        }
    }
}
