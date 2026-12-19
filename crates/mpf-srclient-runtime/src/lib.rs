//! Native x86/x64 implementation of Wine 11.22 `srclient.dll`.
//!
//! Wine 11.22 defines eleven unimplemented exports, two `sfc_os` forwarders,
//! and the shared `winecrt0` default DLL entry point. This runtime preserves
//! those source-defined behaviors and does not add System Restore functionality.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-srclient-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 13] = *b"srclient.dll\0";

    macro_rules! stubs {
        ($($symbol:ident => $storage:ident = $name:literal),+ $(,)?) => {
            $(
                #[cfg(all(windows, not(test)))]
                static $storage: [u8; $name.len()] = *$name;

                /// Unknown-signature Wine stub. It repeatedly raises the Wine stub exception.
                ///
                /// # Safety
                /// Enter only through the native ABI; exception handling may unwind the call.
                #[cfg(all(windows, not(test), target_arch = "x86_64"))]
                #[unsafe(no_mangle)]
                #[unsafe(naked)]
                pub unsafe extern "C" fn $symbol() -> ! {
                    core::arch::naked_asm!(
                        ".seh_proc {entry}",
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

                /// Unknown-signature Wine stub. It repeatedly raises the Wine stub exception.
                ///
                /// # Safety
                /// Enter only through the native ABI; exception handling may unwind the call.
                #[cfg(all(windows, not(test), target_arch = "x86"))]
                #[unsafe(no_mangle)]
                #[unsafe(naked)]
                pub unsafe extern "C" fn $symbol() -> ! {
                    core::arch::naked_asm!(
                        "and esp, -16",
                        "sub esp, 16",
                        "call 3f",
                        "2:",
                        ".long {module} - 2b",
                        ".long {function} - 2b",
                        ".long {raise} - 2b",
                        "3:",
                        "pop ecx",
                        "mov eax, [ecx]",
                        "add eax, ecx",
                        "mov [esp], eax",
                        "mov eax, [ecx + 4]",
                        "add eax, ecx",
                        "mov [esp + 4], eax",
                        "mov eax, [ecx + 8]",
                        "add eax, ecx",
                        "mov [esp + 8], eax",
                        "4:",
                        "mov edx, [esp + 8]",
                        "mov eax, esp",
                        "push eax",
                        "push {count}",
                        "push {flags}",
                        "push {code}",
                        "call dword ptr [edx]",
                        "jmp 4b",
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
            const STUBS: &[(&str, &[u8])] = &[$((stringify!($symbol), $name)),+];
        };
    }

    stubs! {
        mpf_SysprepCleanup => SYSPREP_CLEANUP = b"SysprepCleanup\0",
        mpf_SysprepGeneralize => SYSPREP_GENERALIZE = b"SysprepGeneralize\0",
        mpf_DisableSR => DISABLE_SR = b"DisableSR\0",
        mpf_DisableSRInternal => DISABLE_SR_INTERNAL = b"DisableSRInternal\0",
        mpf_EnableSR => ENABLE_SR = b"EnableSR\0",
        mpf_EnableSREx => ENABLE_SR_EX = b"EnableSREx\0",
        mpf_EnableSRInternal => ENABLE_SR_INTERNAL = b"EnableSRInternal\0",
        mpf_SRNewSystemId => SR_NEW_SYSTEM_ID = b"SRNewSystemId\0",
        mpf_SRRemoveRestorePoint => SR_REMOVE_RESTORE_POINT = b"SRRemoveRestorePoint\0",
        mpf_SRSetRestorePointInternal => SR_SET_RESTORE_POINT_INTERNAL = b"SRSetRestorePointInternal\0",
        mpf_SetSRStateAfterSetup => SET_SR_STATE_AFTER_SETUP = b"SetSRStateAfterSetup\0",
    }

    /// Wine's shared default `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by `DisableThreadLibraryCalls`.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_srclient_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            unsafe { (native::DisableThreadLibraryCalls)(module) };
        }
        1
    }

    #[cfg(all(windows, not(test)))]
    #[allow(non_upper_case_globals)]
    mod native {
        use super::c_void;

        unsafe extern "system" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_DisableThreadLibraryCalls")]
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

        thread_local! {
            pub static DISABLE_CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            DISABLE_CALLS.with(|calls| calls.borrow_mut().push(module as usize));
            0
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const EXPECTED_STUBS: [&str; 11] = [
            "SysprepCleanup",
            "SysprepGeneralize",
            "DisableSR",
            "DisableSRInternal",
            "EnableSR",
            "EnableSREx",
            "EnableSRInternal",
            "SRNewSystemId",
            "SRRemoveRestorePoint",
            "SRSetRestorePointInternal",
            "SetSRStateAfterSetup",
        ];

        #[test]
        fn stub_exports_and_payloads_match_the_pinned_spec() {
            let spec = include_str!("../tests/data/srclient.spec");
            let names: Vec<_> = spec
                .lines()
                .filter_map(|line| line.split_once(" stub ").map(|(_, name)| name))
                .collect();
            assert_eq!(names, EXPECTED_STUBS);
            assert_eq!(MODULE, *b"srclient.dll\0");
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(STUBS.len(), EXPECTED_STUBS.len());
            for (index, (symbol, name)) in STUBS.iter().enumerate() {
                assert_eq!(*symbol, format!("mpf_{}", EXPECTED_STUBS[index]));
                assert_eq!(name.last(), Some(&0));
                assert_eq!(&name[..name.len() - 1], EXPECTED_STUBS[index].as_bytes());
            }
        }

        #[test]
        fn default_entry_disables_thread_notifications_only_on_attach() {
            for reason in [0, 1, 2, 3, 4, u32::MAX] {
                native::DISABLE_CALLS.with(|calls| calls.borrow_mut().clear());
                let module = 0x1234usize as *mut c_void;
                assert_eq!(
                    unsafe { mpf_srclient_entry(module, reason, usize::MAX as *mut c_void) },
                    1
                );
                native::DISABLE_CALLS.with(|calls| {
                    let expected: &[usize] = if reason == DLL_PROCESS_ATTACH {
                        &[0x1234]
                    } else {
                        &[]
                    };
                    assert_eq!(calls.borrow().as_slice(), expected);
                });
            }
        }

        #[test]
        fn source_snapshots_identify_the_forwarders_and_stub_implementation() {
            let spec = include_str!("../tests/data/srclient.spec");
            assert!(spec.contains("SRSetRestorePointA(ptr ptr) sfc_os.SRSetRestorePointA"));
            assert!(spec.contains("SRSetRestorePointW(ptr ptr) sfc_os.SRSetRestorePointW"));
            assert!(include_str!("../tests/data/Makefile.in").contains("MODULE    = srclient.dll"));
            assert!(include_str!("../tests/data/exception.c")
                .contains("ExceptionCode    = EXCEPTION_WINE_STUB"));
            assert!(include_str!("../tests/data/stub.c")
                .contains("for (;;) RaiseException( EXCEPTION_WINE_STUB"));
            assert!(
                include_str!("../tests/data/import.c").contains("__wine_spec_unimplemented_stub")
            );
            assert!(include_str!("../tests/data/dll_main.c")
                .contains("DisableThreadLibraryCalls( inst )"));
            assert!(include_str!("../tests/data/spec32.c").contains(".L__wine_spec_forwards"));
        }
    }
}

#[cfg(windows)]
pub use runtime::*;

#[cfg(all(windows, not(test)))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}
