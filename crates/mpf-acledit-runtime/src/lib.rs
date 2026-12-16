//! Native port of Wine 11.22 `dlls/acledit/main.c`, `acledit.spec`, and
//! `libs/winecrt0/{dll_main,stub}.c`. The `FIXME` diagnostic is omitted.
//!
//! Build the Windows x86/x64 staticlib with `-C panic=abort`, then link with
//! `acledit[-i686].def` and kernel32, without CRT startup or automatic exports.
//! Set the nonexported entry point to `mpf_acledit_entry` on x64, or
//! `_mpf_acledit_entry@12` on x86. The separate `DllMain` export is ordinal 5.
//! `PRIVATE` excludes entries from import libraries, not PE export lookup.
//!
//! Only `FMExtensionProcW` and `DllMain` have known signatures. Wine's generated
//! unknown-signature stubs call the nonreturning C stub handler without ever
//! cleaning up the caller's arguments (`tools/winebuild/import.c:output_stubs`).
//! Our six C-ABI entries likewise read no caller arguments and never return;
//! in particular their x86 symbols have no invented stdcall byte count.
//!
//! There is no allocator, TLS, Rust runtime initialization, or MPF model
//! dependency. Non-Windows builds are inert except for unit tests.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-acledit-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;
    #[cfg(test)]
    use core::ffi::{c_char, CStr};

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 12] = *b"acledit.dll\0";

    // Keep the exception path entirely outside Rust-generated frames: even an
    // extern C-unwind function gets an abort landing pad with panic=abort.
    // Naked assembly also avoids assigning guessed signatures/stack pops to
    // Wine's unknown-signature stubs. No caller arguments are read or popped.
    macro_rules! stubs {
        ($($symbol:ident => $storage:ident = $name:literal),+ $(,)?) => {
            $(
                #[cfg(all(windows, not(test)))]
                static $storage: [u8; $name.len()] = *$name;

                /// Unknown-signature Wine stub: raises EXCEPTION_WINE_STUB and
                /// retries if RaiseException returns, exactly as winecrt0/stub.c.
                ///
                /// # Safety
                /// Enter through the native Windows ABI. A native handler may
                /// unwind out; this noncontinuable exception cannot be resumed.
                #[cfg(all(windows, not(test), target_arch = "x86_64"))]
                #[unsafe(no_mangle)]
                #[unsafe(naked)]
                pub unsafe extern "C" fn $symbol() -> ! {
                    core::arch::naked_asm!(
                        ".seh_proc {entry}",
                        // 32 bytes of shadow space, two ULONG_PTRs, alignment.
                        "sub rsp, 56",
                        ".seh_stackalloc 56",
                        ".seh_endprologue",
                        "lea rax, [rip + {module}]",
                        "mov [rsp + 32], rax",
                        "lea rax, [rip + {function}]",
                        "mov [rsp + 40], rax",
                        "2:",
                        "lea r9, [rsp + 32]",
                        "mov r8d, {count}",
                        "mov edx, {flags}",
                        "mov ecx, {code}",
                        "call qword ptr [rip + {raise}]",
                        "jmp 2b",
                        ".seh_endproc",
                        entry = sym $symbol,
                        module = sym MODULE,
                        function = sym $storage,
                        raise = sym native::RaiseException,
                        code = const EXCEPTION_WINE_STUB,
                        flags = const EXCEPTION_NONCONTINUABLE,
                        count = const EXCEPTION_ARGUMENT_COUNT,
                    );
                }

                /// Unknown-signature Wine stub; never returns or pops arguments.
                ///
                /// # Safety
                /// Same native exception contract as the x64 implementation.
                #[cfg(all(windows, not(test), target_arch = "x86"))]
                #[unsafe(no_mangle)]
                #[unsafe(naked)]
                pub unsafe extern "C" fn $symbol() -> ! {
                    core::arch::naked_asm!(
                        // No return path needs the original ESP. Native x86 SEH
                        // uses the caller's registration, not a Rust personality.
                        "and esp, -16",
                        "sub esp, 16",
                        "mov eax, offset {module}",
                        "mov [esp], eax",
                        "mov eax, offset {function}",
                        "mov [esp + 4], eax",
                        "2:",
                        "mov eax, esp",
                        "push eax",
                        "push {count}",
                        "push {flags}",
                        "push {code}",
                        // The real stdcall RaiseException pops these 16 bytes.
                        "call dword ptr [{raise}]",
                        "jmp 2b",
                        module = sym MODULE,
                        function = sym $storage,
                        raise = sym native::RaiseException,
                        code = const EXCEPTION_WINE_STUB,
                        flags = const EXCEPTION_NONCONTINUABLE,
                        count = const EXCEPTION_ARGUMENT_COUNT,
                    );
                }
            )+

            #[cfg(test)]
            const STUBS: &[(&str, &[u8])] = &[
                $((stringify!($symbol), $name)),+
            ];
        };
    }

    stubs! {
        mpf_EditAuditInfo => AUDIT = b"EditAuditInfo\0",
        mpf_EditOwnerInfo => OWNER = b"EditOwnerInfo\0",
        mpf_EditPermissionInfo => PERMISSION = b"EditPermissionInfo\0",
        mpf_SedDiscretionaryAclEditor => DISCRETIONARY = b"SedDiscretionaryAclEditor\0",
        mpf_SedSystemAclEditor => SYSTEM = b"SedSystemAclEditor\0",
        mpf_SedTakeOwnership => TAKE_OWNERSHIP = b"SedTakeOwnership\0",
    }

    /// Host-testable layout of the ULONG_PTR[2] constructed in the assembly.
    #[cfg(test)]
    fn stub_arguments(function: *const c_char) -> [usize; EXCEPTION_ARGUMENT_COUNT as usize] {
        [MODULE.as_ptr() as usize, function as usize]
    }

    /// Wine's LONG WINAPI FMExtensionProcW(HWND, WPARAM, LPARAM).
    /// No argument is dereferenced, including invalid or null HWND values.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub extern "system" fn mpf_FMExtensionProcW(
        _window: *mut c_void,
        _event: usize,
        _parameter: isize,
    ) -> i32 {
        0
    }

    /// Default winecrt0 DllMain, also accessible by name and ordinal 5.
    ///
    /// # Safety
    /// `module` must be a module handle accepted by DisableThreadLibraryCalls
    /// when `reason` is DLL_PROCESS_ATTACH. Other arguments are ignored.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_DllMain(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            // Failure does not fail DLL attachment, matching dll_main.c.
            unsafe { (native::DisableThreadLibraryCalls)(module) };
        }
        1
    }

    /// Loader entry point only; intentionally absent from both definition files.
    ///
    /// # Safety
    /// Arguments must be those supplied by the Windows DLL loader.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_acledit_entry(
        module: *mut c_void,
        reason: u32,
        reserved: *mut c_void,
    ) -> i32 {
        unsafe { mpf_DllMain(module, reason, reserved) }
    }

    #[cfg(all(windows, not(test)))]
    #[allow(non_upper_case_globals)]
    mod native {
        use core::ffi::c_void;

        // Explicit IAT names, matching mpf-version-runtime. The linker supplies
        // kernel32; there is no acledit import library or runtime model involved.
        unsafe extern "system" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_DisableThreadLibraryCalls")]
            // LLVM adds the leading COFF underscore to x86 static symbols.
            #[cfg_attr(target_arch = "x86", link_name = "_imp__DisableThreadLibraryCalls@4")]
            pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32;

            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_RaiseException")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__RaiseException@16")]
            pub static RaiseException:
                unsafe extern "system-unwind" fn(u32, u32, u32, *const usize);
        }
    }

    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    mod native {
        use core::cell::RefCell;
        use core::ffi::c_void;

        std::thread_local! {
            pub static DISABLED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            DISABLED.with(|calls| calls.borrow_mut().push(module as usize));
            0 // Failure must be ignored by DllMain, too.
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use core::mem::{align_of, size_of};

        #[test]
        fn windows_scalar_and_exception_argument_layouts() {
            assert_eq!(size_of::<i32>(), 4); // LONG and BOOL, including Windows x64.
            assert_eq!(size_of::<u32>(), 4); // DWORD reason/code/flags/count.
            assert_eq!(size_of::<usize>(), size_of::<*mut c_void>()); // WPARAM, ULONG_PTR.
            assert_eq!(size_of::<isize>(), size_of::<*mut c_void>()); // LPARAM.
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            let _: extern "system" fn(*mut c_void, usize, isize) -> i32 = mpf_FMExtensionProcW;
            let _: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 = mpf_DllMain;
            let _: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                mpf_acledit_entry;
        }

        #[test]
        fn fm_extension_ignores_full_width_raw_arguments() {
            for window in [0, 1, usize::MAX] {
                for event in [0, 1, u32::MAX as usize, usize::MAX] {
                    for parameter in [0, -1, isize::MIN, isize::MAX] {
                        assert_eq!(
                            mpf_FMExtensionProcW(window as *mut c_void, event, parameter),
                            0
                        );
                    }
                }
            }
        }

        #[test]
        fn entry_and_export_disable_threads_only_on_attach_and_ignore_failure() {
            for callback in [mpf_DllMain, mpf_acledit_entry] {
                native::DISABLED.with(|calls| calls.borrow_mut().clear());
                let module = core::ptr::dangling_mut::<c_void>();
                for reason in [0, 1, 2, 3, 4, u32::MAX] {
                    assert_eq!(
                        unsafe { callback(module, reason, core::ptr::null_mut()) },
                        1
                    );
                }
                native::DISABLED.with(|calls| assert_eq!(*calls.borrow(), [module as usize]));
            }
        }

        #[test]
        fn stub_metadata_is_exactly_two_persistent_string_pointers() {
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(&MODULE, b"acledit.dll\0");
            let expected = [
                "EditAuditInfo",
                "EditOwnerInfo",
                "EditPermissionInfo",
                "SedDiscretionaryAclEditor",
                "SedSystemAclEditor",
                "SedTakeOwnership",
            ];
            assert_eq!(STUBS.len(), expected.len());
            for ((symbol, bytes), expected) in STUBS.iter().zip(expected) {
                let function = CStr::from_bytes_with_nul(bytes).unwrap();
                assert_eq!(*symbol, format!("mpf_{expected}"));
                assert_eq!(function.to_bytes(), expected.as_bytes());
                assert_eq!(function.to_bytes_with_nul().last(), Some(&0));
                let args = stub_arguments(function.as_ptr());
                assert_eq!(args, [MODULE.as_ptr() as usize, function.as_ptr() as usize]);
                // The integer slots carry actual string addresses, not record
                // pointers or temporary copies. Backing survives this helper.
                assert_eq!(
                    unsafe { CStr::from_ptr(args[0] as *const _) }.to_bytes_with_nul(),
                    &MODULE
                );
                assert_eq!(unsafe { CStr::from_ptr(args[1] as *const _) }, function);
            }
        }

        #[test]
        fn both_definition_tables_have_exact_ordinals_aliases_and_private_marks() {
            let names = [
                "EditAuditInfo",
                "EditOwnerInfo",
                "EditPermissionInfo",
                "FMExtensionProcW",
                "DllMain",
                "SedDiscretionaryAclEditor",
                "SedSystemAclEditor",
                "SedTakeOwnership",
            ];
            for (definition, x86) in [
                (include_str!("../acledit.def"), false),
                (include_str!("../acledit-i686.def"), true),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY acledit.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).filter(|row| !row.is_empty()).collect();
                assert_eq!(rows.len(), 8);
                for (index, (row, name)) in rows.iter().zip(names).enumerate() {
                    let bytes = if x86 && matches!(index, 3 | 4) {
                        "@12"
                    } else {
                        ""
                    };
                    let private = if index == 3 { "" } else { " PRIVATE" };
                    assert_eq!(
                        *row,
                        format!("{name}=mpf_{name}{bytes} @{}{private}", index + 1)
                    );
                }
                assert!(!definition.contains("NONAME"));
                assert!(!definition.contains("mpf_acledit_entry"));
            }
        }
    }
}

#[cfg(windows)]
pub use runtime::*;

#[cfg(all(windows, not(test), any(target_arch = "x86", target_arch = "x86_64")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    // Last resort for an implementation bug, never a Wine stub exception path.
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}
