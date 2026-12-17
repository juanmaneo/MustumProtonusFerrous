//! Native x86/x64 port of Wine 11.22 utildll.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/utildll/{Makefile.in,utildll.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All thirty-six exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-utildll-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 12] = *b"utildll.dll\0";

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
        mpf_AsyncDeviceEnumerate => ASYNC_DEVICE_ENUMERATE = b"AsyncDeviceEnumerate\0",
        mpf_CachedGetUserFromSid => CACHED_GET_USER_FROM_SID = b"CachedGetUserFromSid\0",
        mpf_CalculateDiffTime => CALCULATE_DIFF_TIME = b"CalculateDiffTime\0",
        mpf_CalculateElapsedTime => CALCULATE_ELAPSED_TIME = b"CalculateElapsedTime\0",
        mpf_CompareElapsedTime => COMPARE_ELAPSED_TIME = b"CompareElapsedTime\0",
        mpf_ConfigureModem => CONFIGURE_MODEM = b"ConfigureModem\0",
        mpf_CtxGetAnyDCName => CTX_GET_ANY_DC_NAME = b"CtxGetAnyDCName\0",
        mpf_CurrentDateTimeString => CURRENT_DATE_TIME_STRING = b"CurrentDateTimeString\0",
        mpf_DateTimeString => DATE_TIME_STRING = b"DateTimeString\0",
        mpf_ElapsedTimeString => ELAPSED_TIME_STRING = b"ElapsedTimeString\0",
        mpf_EnumerateMultiUserServers => ENUMERATE_MULTI_USER_SERVERS = b"EnumerateMultiUserServers\0",
        mpf_FormDecoratedAsyncDeviceName => FORM_DECORATED_ASYNC_DEVICE_NAME = b"FormDecoratedAsyncDeviceName\0",
        mpf_GetAssociatedPortName => GET_ASSOCIATED_PORT_NAME = b"GetAssociatedPortName\0",
        mpf_GetSystemMessageA => GET_SYSTEM_MESSAGE_A = b"GetSystemMessageA\0",
        mpf_GetSystemMessageW => GET_SYSTEM_MESSAGE_W = b"GetSystemMessageW\0",
        mpf_GetUnknownString => GET_UNKNOWN_STRING = b"GetUnknownString\0",
        mpf_GetUserFromSid => GET_USER_FROM_SID = b"GetUserFromSid\0",
        mpf_HaveAnonymousUsersChanged => HAVE_ANONYMOUS_USERS_CHANGED = b"HaveAnonymousUsersChanged\0",
        mpf_InitializeAnonymousUserCompareList => INITIALIZE_ANONYMOUS_USER_COMPARE_LIST = b"InitializeAnonymousUserCompareList\0",
        mpf_InstallModem => INSTALL_MODEM = b"InstallModem\0",
        mpf_IsPartOfDomain => IS_PART_OF_DOMAIN = b"IsPartOfDomain\0",
        mpf_NetBIOSDeviceEnumerate => NET_BIOS_DEVICE_ENUMERATE = b"NetBIOSDeviceEnumerate\0",
        mpf_NetworkDeviceEnumerate => NETWORK_DEVICE_ENUMERATE = b"NetworkDeviceEnumerate\0",
        mpf_ParseDecoratedAsyncDeviceName => PARSE_DECORATED_ASYNC_DEVICE_NAME = b"ParseDecoratedAsyncDeviceName\0",
        mpf_QueryCurrentWinStation => QUERY_CURRENT_WIN_STATION = b"QueryCurrentWinStation\0",
        mpf_RegGetNetworkDeviceName => REG_GET_NETWORK_DEVICE_NAME = b"RegGetNetworkDeviceName\0",
        mpf_RegGetNetworkServiceName => REG_GET_NETWORK_SERVICE_NAME = b"RegGetNetworkServiceName\0",
        mpf_SetupAsyncCdConfig => SETUP_ASYNC_CD_CONFIG = b"SetupAsyncCdConfig\0",
        mpf_StandardErrorMessage => STANDARD_ERROR_MESSAGE = b"StandardErrorMessage\0",
        mpf_StrAsyncConnectState => STR_ASYNC_CONNECT_STATE = b"StrAsyncConnectState\0",
        mpf_StrConnectState => STR_CONNECT_STATE = b"StrConnectState\0",
        mpf_StrProcessState => STR_PROCESS_STATE = b"StrProcessState\0",
        mpf_StrSdClass => STR_SD_CLASS = b"StrSdClass\0",
        mpf_StrSystemWaitReason => STR_SYSTEM_WAIT_REASON = b"StrSystemWaitReason\0",
        mpf_TestUserForAdmin => TEST_USER_FOR_ADMIN = b"TestUserForAdmin\0",
        mpf_WinEnumerateDevices => WIN_ENUMERATE_DEVICES = b"WinEnumerateDevices\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_utildll_entry(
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
                mpf_utildll_entry;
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
            assert_eq!(&MODULE, b"utildll.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 36);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "AsyncDeviceEnumerate",
                "CachedGetUserFromSid",
                "CalculateDiffTime",
                "CalculateElapsedTime",
                "CompareElapsedTime",
                "ConfigureModem",
                "CtxGetAnyDCName",
                "CurrentDateTimeString",
                "DateTimeString",
                "ElapsedTimeString",
                "EnumerateMultiUserServers",
                "FormDecoratedAsyncDeviceName",
                "GetAssociatedPortName",
                "GetSystemMessageA",
                "GetSystemMessageW",
                "GetUnknownString",
                "GetUserFromSid",
                "HaveAnonymousUsersChanged",
                "InitializeAnonymousUserCompareList",
                "InstallModem",
                "IsPartOfDomain",
                "NetBIOSDeviceEnumerate",
                "NetworkDeviceEnumerate",
                "ParseDecoratedAsyncDeviceName",
                "QueryCurrentWinStation",
                "RegGetNetworkDeviceName",
                "RegGetNetworkServiceName",
                "SetupAsyncCdConfig",
                "StandardErrorMessage",
                "StrAsyncConnectState",
                "StrConnectState",
                "StrProcessState",
                "StrSdClass",
                "StrSystemWaitReason",
                "TestUserForAdmin",
                "WinEnumerateDevices",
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
        fn definitions_export_only_thirty_six_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../utildll.def"),
                include_str!("../utildll-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY utildll.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 36);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_utildll_entry"));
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
