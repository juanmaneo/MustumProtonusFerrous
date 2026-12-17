//! Native x86/x64 port of Wine 11.22 regapi.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/regapi/{Makefile.in,regapi.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All sixty-nine exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-regapi-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 11] = *b"regapi.dll\0";

    // Naked entries avoid guessed argument cleanup and Rust abort landing pads
    // when caller SEH unwinds out of a noncontinuable Wine stub exception.
    macro_rules! stubs {
        ($($symbol:ident => $storage:ident = $name:literal),+ $(,)?) => {
            $(
                #[cfg(all(windows, not(test)))]
                static $storage: [u8; $name.len()] = *$name;

                /// Raises the Wine stub exception, retrying if RaiseException returns.
                ///
                /// # Safety
                /// Enter through the native ABI; caller SEH may unwind out of this stub.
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

                /// Unknown-signature Wine stub; never returns or pops caller arguments.
                ///
                /// # Safety
                /// Same native exception contract as the x64 implementation.
                #[cfg(all(windows, not(test), target_arch = "x86"))]
                #[unsafe(no_mangle)]
                #[unsafe(naked)]
                pub unsafe extern "C" fn $symbol() -> ! {
                    core::arch::naked_asm!(
                        // The call's return PC anchors three relative offsets.
                        // Only volatile eax/ecx/edx and private stack slots are
                        // used; caller SEH and nonvolatile registers are intact.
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
                        // Keep both payload pointers stable across retries,
                        // but reread the RaiseException IAT slot each time.
                        "mov edx, [esp + 8]",
                        "mov eax, esp",
                        "push eax",
                        "push {count}",
                        "push {flags}",
                        "push {code}",
                        // stdcall cleans up only RaiseException's arguments.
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
            const STUBS: &[(&str, &[u8])] = &[
                $((stringify!($symbol), $name)),+
            ];
        };
    }

    stubs! {
        mpf_RegBuildNumberQuery => REG_BUILD_NUMBER_QUERY = b"RegBuildNumberQuery\0",
        mpf_RegCdCreateA => REG_CD_CREATE_A = b"RegCdCreateA\0",
        mpf_RegCdCreateW => REG_CD_CREATE_W = b"RegCdCreateW\0",
        mpf_RegCdDeleteA => REG_CD_DELETE_A = b"RegCdDeleteA\0",
        mpf_RegCdDeleteW => REG_CD_DELETE_W = b"RegCdDeleteW\0",
        mpf_RegCdEnumerateA => REG_CD_ENUMERATE_A = b"RegCdEnumerateA\0",
        mpf_RegCdEnumerateW => REG_CD_ENUMERATE_W = b"RegCdEnumerateW\0",
        mpf_RegCdQueryA => REG_CD_QUERY_A = b"RegCdQueryA\0",
        mpf_RegCdQueryW => REG_CD_QUERY_W = b"RegCdQueryW\0",
        mpf_RegCloseServer => REG_CLOSE_SERVER = b"RegCloseServer\0",
        mpf_RegConsoleShadowQueryA => REG_CONSOLE_SHADOW_QUERY_A = b"RegConsoleShadowQueryA\0",
        mpf_RegConsoleShadowQueryW => REG_CONSOLE_SHADOW_QUERY_W = b"RegConsoleShadowQueryW\0",
        mpf_RegDefaultUserConfigQueryA => REG_DEFAULT_USER_CONFIG_QUERY_A = b"RegDefaultUserConfigQueryA\0",
        mpf_RegDefaultUserConfigQueryW => REG_DEFAULT_USER_CONFIG_QUERY_W = b"RegDefaultUserConfigQueryW\0",
        mpf_RegDenyTSConnectionsPolicy => REG_DENY_TS_CONNECTIONS_POLICY = b"RegDenyTSConnectionsPolicy\0",
        mpf_RegFreeUtilityCommandList => REG_FREE_UTILITY_COMMAND_LIST = b"RegFreeUtilityCommandList\0",
        mpf_RegGetMachinePolicy => REG_GET_MACHINE_POLICY = b"RegGetMachinePolicy\0",
        mpf_RegGetMachinePolicyEx => REG_GET_MACHINE_POLICY_EX = b"RegGetMachinePolicyEx\0",
        mpf_RegGetTServerVersion => REG_GET_T_SERVER_VERSION = b"RegGetTServerVersion\0",
        mpf_RegGetUserConfigFromUserParameters => REG_GET_USER_CONFIG_FROM_USER_PARAMETERS = b"RegGetUserConfigFromUserParameters\0",
        mpf_RegGetUserPolicy => REG_GET_USER_POLICY = b"RegGetUserPolicy\0",
        mpf_RegIsMachineInHelpMode => REG_IS_MACHINE_IN_HELP_MODE = b"RegIsMachineInHelpMode\0",
        mpf_RegIsMachinePolicyAllowHelp => REG_IS_MACHINE_POLICY_ALLOW_HELP = b"RegIsMachinePolicyAllowHelp\0",
        mpf_RegIsTServer => REG_IS_T_SERVER = b"RegIsTServer\0",
        mpf_RegMergeUserConfigWithUserParameters => REG_MERGE_USER_CONFIG_WITH_USER_PARAMETERS = b"RegMergeUserConfigWithUserParameters\0",
        mpf_RegOpenServerA => REG_OPEN_SERVER_A = b"RegOpenServerA\0",
        mpf_RegOpenServerW => REG_OPEN_SERVER_W = b"RegOpenServerW\0",
        mpf_RegPdCreateA => REG_PD_CREATE_A = b"RegPdCreateA\0",
        mpf_RegPdCreateW => REG_PD_CREATE_W = b"RegPdCreateW\0",
        mpf_RegPdDeleteA => REG_PD_DELETE_A = b"RegPdDeleteA\0",
        mpf_RegPdDeleteW => REG_PD_DELETE_W = b"RegPdDeleteW\0",
        mpf_RegPdEnumerateA => REG_PD_ENUMERATE_A = b"RegPdEnumerateA\0",
        mpf_RegPdEnumerateW => REG_PD_ENUMERATE_W = b"RegPdEnumerateW\0",
        mpf_RegPdQueryA => REG_PD_QUERY_A = b"RegPdQueryA\0",
        mpf_RegPdQueryW => REG_PD_QUERY_W = b"RegPdQueryW\0",
        mpf_RegQueryOEMId => REG_QUERY_OEM_ID = b"RegQueryOEMId\0",
        mpf_RegQueryUtilityCommandList => REG_QUERY_UTILITY_COMMAND_LIST = b"RegQueryUtilityCommandList\0",
        mpf_RegSAMUserConfig => REG_SAM_USER_CONFIG = b"RegSAMUserConfig\0",
        mpf_RegUserConfigDelete => REG_USER_CONFIG_DELETE = b"RegUserConfigDelete\0",
        mpf_RegUserConfigQuery => REG_USER_CONFIG_QUERY = b"RegUserConfigQuery\0",
        mpf_RegUserConfigRename => REG_USER_CONFIG_RENAME = b"RegUserConfigRename\0",
        mpf_RegUserConfigSet => REG_USER_CONFIG_SET = b"RegUserConfigSet\0",
        mpf_RegWdCreateA => REG_WD_CREATE_A = b"RegWdCreateA\0",
        mpf_RegWdCreateW => REG_WD_CREATE_W = b"RegWdCreateW\0",
        mpf_RegWdDeleteA => REG_WD_DELETE_A = b"RegWdDeleteA\0",
        mpf_RegWdDeleteW => REG_WD_DELETE_W = b"RegWdDeleteW\0",
        mpf_RegWdEnumerateA => REG_WD_ENUMERATE_A = b"RegWdEnumerateA\0",
        mpf_RegWdEnumerateW => REG_WD_ENUMERATE_W = b"RegWdEnumerateW\0",
        mpf_RegWdQueryA => REG_WD_QUERY_A = b"RegWdQueryA\0",
        mpf_RegWdQueryW => REG_WD_QUERY_W = b"RegWdQueryW\0",
        mpf_RegWinStationAccessCheck => REG_WIN_STATION_ACCESS_CHECK = b"RegWinStationAccessCheck\0",
        mpf_RegWinStationCreateA => REG_WIN_STATION_CREATE_A = b"RegWinStationCreateA\0",
        mpf_RegWinStationCreateW => REG_WIN_STATION_CREATE_W = b"RegWinStationCreateW\0",
        mpf_RegWinStationDeleteA => REG_WIN_STATION_DELETE_A = b"RegWinStationDeleteA\0",
        mpf_RegWinStationDeleteW => REG_WIN_STATION_DELETE_W = b"RegWinStationDeleteW\0",
        mpf_RegWinStationEnumerateA => REG_WIN_STATION_ENUMERATE_A = b"RegWinStationEnumerateA\0",
        mpf_RegWinStationEnumerateW => REG_WIN_STATION_ENUMERATE_W = b"RegWinStationEnumerateW\0",
        mpf_RegWinStationQueryA => REG_WIN_STATION_QUERY_A = b"RegWinStationQueryA\0",
        mpf_RegWinStationQueryDefaultSecurity => REG_WIN_STATION_QUERY_DEFAULT_SECURITY = b"RegWinStationQueryDefaultSecurity\0",
        mpf_RegWinStationQueryEx => REG_WIN_STATION_QUERY_EX = b"RegWinStationQueryEx\0",
        mpf_RegWinStationQueryNumValueW => REG_WIN_STATION_QUERY_NUM_VALUE_W = b"RegWinStationQueryNumValueW\0",
        mpf_RegWinStationQuerySecurityA => REG_WIN_STATION_QUERY_SECURITY_A = b"RegWinStationQuerySecurityA\0",
        mpf_RegWinStationQuerySecurityW => REG_WIN_STATION_QUERY_SECURITY_W = b"RegWinStationQuerySecurityW\0",
        mpf_RegWinStationQueryValueW => REG_WIN_STATION_QUERY_VALUE_W = b"RegWinStationQueryValueW\0",
        mpf_RegWinStationQueryW => REG_WIN_STATION_QUERY_W = b"RegWinStationQueryW\0",
        mpf_RegWinStationSetNumValueW => REG_WIN_STATION_SET_NUM_VALUE_W = b"RegWinStationSetNumValueW\0",
        mpf_RegWinStationSetSecurityA => REG_WIN_STATION_SET_SECURITY_A = b"RegWinStationSetSecurityA\0",
        mpf_RegWinStationSetSecurityW => REG_WIN_STATION_SET_SECURITY_W = b"RegWinStationSetSecurityW\0",
        mpf_WaitForTSConnectionsPolicyChanges => WAIT_FOR_TS_CONNECTIONS_POLICY_CHANGES = b"WaitForTSConnectionsPolicyChanges\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_regapi_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            // Default winecrt0 ignores failure and always returns TRUE.
            unsafe { (native::DisableThreadLibraryCalls)(module) };
        }
        1
    }

    #[cfg(all(windows, not(test)))]
    #[allow(non_upper_case_globals)]
    mod native {
        use core::ffi::c_void;

        unsafe extern "system" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_DisableThreadLibraryCalls")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__DisableThreadLibraryCalls@4")]
            pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32;
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_RaiseException")]
            // LLVM adds the leading COFF underscore to x86 static symbols.
            #[cfg_attr(target_arch = "x86", link_name = "_imp__RaiseException@16")]
            pub static RaiseException:
                unsafe extern "system-unwind" fn(u32, u32, u32, *const usize);
        }
    }

    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    mod native {
        use core::cell::{Cell, RefCell};
        use core::ffi::c_void;

        std::thread_local! {
            pub static CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
            pub static RESULT: Cell<i32> = const { Cell::new(0) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            CALLS.with(|calls| calls.borrow_mut().push(module as usize));
            RESULT.with(Cell::get)
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use core::ffi::CStr;
        use core::mem::{align_of, size_of};

        #[test]
        fn default_entry_uses_system_abi_ignores_reserved_and_backend_failure() {
            let entry: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                mpf_regapi_entry;
            assert_eq!(size_of::<i32>(), 4);
            let mut reserved = [0xa5u8; 32];
            for result in [0, 1, -1] {
                native::RESULT.with(|value| value.set(result));
                for module in [0usize, 1, 0x1234, usize::MAX] {
                    native::CALLS.with(|calls| calls.borrow_mut().clear());
                    for pointer in [0, 1, usize::MAX, reserved.as_mut_ptr() as usize] {
                        for reason in [0, 1, 2, 3, 4, u32::MAX] {
                            assert_eq!(
                                unsafe { entry(module as *mut _, reason, pointer as *mut _) },
                                1
                            );
                        }
                    }
                    native::CALLS.with(|calls| assert_eq!(*calls.borrow(), [module; 4]));
                }
            }
            assert_eq!(reserved, [0xa5; 32]);
        }

        #[test]
        fn stub_payload_has_exact_persistent_module_and_function_strings() {
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(&MODULE, b"regapi.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 69);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "RegBuildNumberQuery",
                "RegCdCreateA",
                "RegCdCreateW",
                "RegCdDeleteA",
                "RegCdDeleteW",
                "RegCdEnumerateA",
                "RegCdEnumerateW",
                "RegCdQueryA",
                "RegCdQueryW",
                "RegCloseServer",
                "RegConsoleShadowQueryA",
                "RegConsoleShadowQueryW",
                "RegDefaultUserConfigQueryA",
                "RegDefaultUserConfigQueryW",
                "RegDenyTSConnectionsPolicy",
                "RegFreeUtilityCommandList",
                "RegGetMachinePolicy",
                "RegGetMachinePolicyEx",
                "RegGetTServerVersion",
                "RegGetUserConfigFromUserParameters",
                "RegGetUserPolicy",
                "RegIsMachineInHelpMode",
                "RegIsMachinePolicyAllowHelp",
                "RegIsTServer",
                "RegMergeUserConfigWithUserParameters",
                "RegOpenServerA",
                "RegOpenServerW",
                "RegPdCreateA",
                "RegPdCreateW",
                "RegPdDeleteA",
                "RegPdDeleteW",
                "RegPdEnumerateA",
                "RegPdEnumerateW",
                "RegPdQueryA",
                "RegPdQueryW",
                "RegQueryOEMId",
                "RegQueryUtilityCommandList",
                "RegSAMUserConfig",
                "RegUserConfigDelete",
                "RegUserConfigQuery",
                "RegUserConfigRename",
                "RegUserConfigSet",
                "RegWdCreateA",
                "RegWdCreateW",
                "RegWdDeleteA",
                "RegWdDeleteW",
                "RegWdEnumerateA",
                "RegWdEnumerateW",
                "RegWdQueryA",
                "RegWdQueryW",
                "RegWinStationAccessCheck",
                "RegWinStationCreateA",
                "RegWinStationCreateW",
                "RegWinStationDeleteA",
                "RegWinStationDeleteW",
                "RegWinStationEnumerateA",
                "RegWinStationEnumerateW",
                "RegWinStationQueryA",
                "RegWinStationQueryDefaultSecurity",
                "RegWinStationQueryEx",
                "RegWinStationQueryNumValueW",
                "RegWinStationQuerySecurityA",
                "RegWinStationQuerySecurityW",
                "RegWinStationQueryValueW",
                "RegWinStationQueryW",
                "RegWinStationSetNumValueW",
                "RegWinStationSetSecurityA",
                "RegWinStationSetSecurityW",
                "WaitForTSConnectionsPolicyChanges",
            ]) {
                let function = CStr::from_bytes_with_nul(bytes).unwrap();
                assert_eq!(*symbol, format!("mpf_{expected}"));
                assert_eq!(function.to_bytes(), expected.as_bytes());
                let args = [MODULE.as_ptr() as usize, function.as_ptr() as usize];
                for _ in 0..2 {
                    assert_eq!(
                        unsafe { CStr::from_ptr(args[0] as *const _) }.to_bytes_with_nul(),
                        &MODULE
                    );
                    assert_eq!(unsafe { CStr::from_ptr(args[1] as *const _) }, function);
                }
            }
        }

        #[test]
        fn definitions_export_only_sixty_nine_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../regapi.def"),
                include_str!("../regapi-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY regapi.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 69);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_regapi_entry"));
                assert!(!definition.contains("PRIVATE"));
                assert!(!definition.contains("DATA"));
            }
        }
    }
}

#[cfg(windows)]
pub use runtime::*;

#[cfg(all(windows, not(test), any(target_arch = "x86", target_arch = "x86_64")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}
