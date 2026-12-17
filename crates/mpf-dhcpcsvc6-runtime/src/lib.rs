//! Native x86/x64 port of Wine 11.22 dhcpcsvc6.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/dhcpcsvc6/{Makefile.in,dhcpcsvc6.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All twenty-two exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-dhcpcsvc6-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 14] = *b"dhcpcsvc6.dll\0";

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
        mpf_Dhcpv6AcquireParameters => DHCPV6_ACQUIRE_PARAMETERS = b"Dhcpv6AcquireParameters\0",
        mpf_Dhcpv6CApiCleanup => DHCPV6_C_API_CLEANUP = b"Dhcpv6CApiCleanup\0",
        mpf_Dhcpv6CApiInitialize => DHCPV6_C_API_INITIALIZE = b"Dhcpv6CApiInitialize\0",
        mpf_Dhcpv6CancelOperation => DHCPV6_CANCEL_OPERATION = b"Dhcpv6CancelOperation\0",
        mpf_Dhcpv6EnableDhcp => DHCPV6_ENABLE_DHCP = b"Dhcpv6EnableDhcp\0",
        mpf_Dhcpv6EnableTracing => DHCPV6_ENABLE_TRACING = b"Dhcpv6EnableTracing\0",
        mpf_Dhcpv6FreeLeaseInfo => DHCPV6_FREE_LEASE_INFO = b"Dhcpv6FreeLeaseInfo\0",
        mpf_Dhcpv6FreeLeaseInfoArray => DHCPV6_FREE_LEASE_INFO_ARRAY = b"Dhcpv6FreeLeaseInfoArray\0",
        mpf_Dhcpv6GetTraceArray => DHCPV6_GET_TRACE_ARRAY = b"Dhcpv6GetTraceArray\0",
        mpf_Dhcpv6GetUserClasses => DHCPV6_GET_USER_CLASSES = b"Dhcpv6GetUserClasses\0",
        mpf_Dhcpv6IsEnabled => DHCPV6_IS_ENABLED = b"Dhcpv6IsEnabled\0",
        mpf_Dhcpv6QueryLeaseInfo => DHCPV6_QUERY_LEASE_INFO = b"Dhcpv6QueryLeaseInfo\0",
        mpf_Dhcpv6QueryLeaseInfoArray => DHCPV6_QUERY_LEASE_INFO_ARRAY = b"Dhcpv6QueryLeaseInfoArray\0",
        mpf_Dhcpv6ReleaseParameters => DHCPV6_RELEASE_PARAMETERS = b"Dhcpv6ReleaseParameters\0",
        mpf_Dhcpv6ReleasePrefix => DHCPV6_RELEASE_PREFIX = b"Dhcpv6ReleasePrefix\0",
        mpf_Dhcpv6ReleasePrefixEx => DHCPV6_RELEASE_PREFIX_EX = b"Dhcpv6ReleasePrefixEx\0",
        mpf_Dhcpv6RenewPrefix => DHCPV6_RENEW_PREFIX = b"Dhcpv6RenewPrefix\0",
        mpf_Dhcpv6RenewPrefixEx => DHCPV6_RENEW_PREFIX_EX = b"Dhcpv6RenewPrefixEx\0",
        mpf_Dhcpv6RequestParams => DHCPV6_REQUEST_PARAMS = b"Dhcpv6RequestParams\0",
        mpf_Dhcpv6RequestPrefix => DHCPV6_REQUEST_PREFIX = b"Dhcpv6RequestPrefix\0",
        mpf_Dhcpv6RequestPrefixEx => DHCPV6_REQUEST_PREFIX_EX = b"Dhcpv6RequestPrefixEx\0",
        mpf_Dhcpv6SetUserClass => DHCPV6_SET_USER_CLASS = b"Dhcpv6SetUserClass\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_dhcpcsvc6_entry(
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
                mpf_dhcpcsvc6_entry;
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
            assert_eq!(&MODULE, b"dhcpcsvc6.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 22);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "Dhcpv6AcquireParameters",
                "Dhcpv6CApiCleanup",
                "Dhcpv6CApiInitialize",
                "Dhcpv6CancelOperation",
                "Dhcpv6EnableDhcp",
                "Dhcpv6EnableTracing",
                "Dhcpv6FreeLeaseInfo",
                "Dhcpv6FreeLeaseInfoArray",
                "Dhcpv6GetTraceArray",
                "Dhcpv6GetUserClasses",
                "Dhcpv6IsEnabled",
                "Dhcpv6QueryLeaseInfo",
                "Dhcpv6QueryLeaseInfoArray",
                "Dhcpv6ReleaseParameters",
                "Dhcpv6ReleasePrefix",
                "Dhcpv6ReleasePrefixEx",
                "Dhcpv6RenewPrefix",
                "Dhcpv6RenewPrefixEx",
                "Dhcpv6RequestParams",
                "Dhcpv6RequestPrefix",
                "Dhcpv6RequestPrefixEx",
                "Dhcpv6SetUserClass",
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
        fn definitions_export_only_twenty_two_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../dhcpcsvc6.def"),
                include_str!("../dhcpcsvc6-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY dhcpcsvc6.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 22);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_dhcpcsvc6_entry"));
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
