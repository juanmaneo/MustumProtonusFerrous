//! Port of the portable logic in Wine's `dlls/mf3216`.
//!
//! `dlls/mf3216` has two inputs. `Makefile.in` sets `MODULE = mf3216.dll` and lists no object
//! files. `mf3216.spec` declares two `stub` exports, with no ordinals and no prototypes. The
//! directory has no `.c` file, so the DLL defines no `DllMain`. `tools/makedep.c` links
//! `winecrt0` into every DLL, which supplies the default `DllMain` from `libs/winecrt0/dll_main.c`.
//! The spec stubs call `__wine_spec_unimplemented_stub` from `libs/winecrt0/stub.c`.
//!
//! Ported:
//! - The module file name from `Makefile.in`: [`MODULE_FILE_NAME`].
//! - The two `stub` exports, in spec order: [`STUB_EXPORTS`].
//! - Stub model (modelled, not ported): [`unimplemented_stub`] and [`export_stub`]. The C stub
//!   never returns. It raises `EXCEPTION_WINE_STUB` with the module and function names, so the
//!   port returns that exception instead.
//! - Default `DllMain` (`libs/winecrt0/dll_main.c`): [`dll_main`]. It returns TRUE for every
//!   reason and disables thread library calls on `DLL_PROCESS_ATTACH`.
//!
//! Skipped:
//! - `ConvertEmfToWmf` and `Mf3216DllInitialize` as functions. The spec gives no prototype and
//!   no ordinal, and no C source is in the tree, so their arguments and return values are unknown.
//!   The port models only what the spec states, which is that each one is an unimplemented stub.
//! - Ordinal numbering: `winebuild` assigns the ordinals, and the spec does not fix them.
//! - `DisableThreadLibraryCalls` itself: an OS call. Only the decision to call it is modelled.
//!   The `inst` and `reserved` arguments of `DllMain` are unused.
//! - `RaiseException` and SEH: the port returns the exception instead of raising it.

/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;
/// `DLL_PROCESS_ATTACH` from `include/winnt.h`.
pub const DLL_PROCESS_ATTACH: u32 = 1;
/// Module name from `MODULE = mf3216.dll` in `Makefile.in`.
pub const MODULE_FILE_NAME: &str = "mf3216.dll";

/// The `stub` exports of `mf3216.spec`, in spec order.
pub const STUB_EXPORTS: [&str; 2] = ["ConvertEmfToWmf", "Mf3216DllInitialize"];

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

/// The spec-file `stub` export `function` of `mf3216.dll`.
pub fn export_stub(function: &str) -> StubException<'_> {
    unimplemented_stub(MODULE_FILE_NAME, function)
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
        assert_eq!(exc.module, "mod.dll");
        assert_eq!(exc.function, "Func");
    }

    #[test]
    fn export_stub_names_every_spec_export() {
        for name in STUB_EXPORTS {
            let exc = export_stub(name);
            assert_eq!(exc.code, EXCEPTION_WINE_STUB);
            assert_eq!(exc.flags, EXCEPTION_NONCONTINUABLE);
            assert_eq!(exc.module, MODULE_FILE_NAME);
            assert_eq!(exc.function, name);
        }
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
