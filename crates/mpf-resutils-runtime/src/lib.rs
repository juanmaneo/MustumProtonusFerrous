//! Native x86/x64 port of Wine 11.22 resutils.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/resutils/{Makefile.in,resutils.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All seventy-one exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-resutils-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 13] = *b"resutils.dll\0";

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
        mpf_ClusWorkerCheckTerminate => CLUS_WORKER_CHECK_TERMINATE = b"ClusWorkerCheckTerminate\0",
        mpf_ClusWorkerCreate => CLUS_WORKER_CREATE = b"ClusWorkerCreate\0",
        mpf_ClusWorkerStart => CLUS_WORKER_START = b"ClusWorkerStart\0",
        mpf_ClusWorkerTerminate => CLUS_WORKER_TERMINATE = b"ClusWorkerTerminate\0",
        mpf_ResUtilAddUnknownProperties => RES_UTIL_ADD_UNKNOWN_PROPERTIES = b"ResUtilAddUnknownProperties\0",
        mpf_ResUtilCreateDirectoryTree => RES_UTIL_CREATE_DIRECTORY_TREE = b"ResUtilCreateDirectoryTree\0",
        mpf_ResUtilDupParameterBlock => RES_UTIL_DUP_PARAMETER_BLOCK = b"ResUtilDupParameterBlock\0",
        mpf_ResUtilDupString => RES_UTIL_DUP_STRING = b"ResUtilDupString\0",
        mpf_ResUtilEnumPrivateProperties => RES_UTIL_ENUM_PRIVATE_PROPERTIES = b"ResUtilEnumPrivateProperties\0",
        mpf_ResUtilEnumProperties => RES_UTIL_ENUM_PROPERTIES = b"ResUtilEnumProperties\0",
        mpf_ResUtilEnumResources => RES_UTIL_ENUM_RESOURCES = b"ResUtilEnumResources\0",
        mpf_ResUtilEnumResourcesEx => RES_UTIL_ENUM_RESOURCES_EX = b"ResUtilEnumResourcesEx\0",
        mpf_ResUtilExpandEnvironmentStrings => RES_UTIL_EXPAND_ENVIRONMENT_STRINGS = b"ResUtilExpandEnvironmentStrings\0",
        mpf_ResUtilFindBinaryProperty => RES_UTIL_FIND_BINARY_PROPERTY = b"ResUtilFindBinaryProperty\0",
        mpf_ResUtilFindDependentDiskResourceDriveLetter => RES_UTIL_FIND_DEPENDENT_DISK_RESOURCE_DRIVE_LETTER = b"ResUtilFindDependentDiskResourceDriveLetter\0",
        mpf_ResUtilFindDwordProperty => RES_UTIL_FIND_DWORD_PROPERTY = b"ResUtilFindDwordProperty\0",
        mpf_ResUtilFindExpandSzProperty => RES_UTIL_FIND_EXPAND_SZ_PROPERTY = b"ResUtilFindExpandSzProperty\0",
        mpf_ResUtilFindExpandedSzProperty => RES_UTIL_FIND_EXPANDED_SZ_PROPERTY = b"ResUtilFindExpandedSzProperty\0",
        mpf_ResUtilFindLongProperty => RES_UTIL_FIND_LONG_PROPERTY = b"ResUtilFindLongProperty\0",
        mpf_ResUtilFindMultiSzProperty => RES_UTIL_FIND_MULTI_SZ_PROPERTY = b"ResUtilFindMultiSzProperty\0",
        mpf_ResUtilFindSzProperty => RES_UTIL_FIND_SZ_PROPERTY = b"ResUtilFindSzProperty\0",
        mpf_ResUtilFreeEnvironment => RES_UTIL_FREE_ENVIRONMENT = b"ResUtilFreeEnvironment\0",
        mpf_ResUtilFreeParameterBlock => RES_UTIL_FREE_PARAMETER_BLOCK = b"ResUtilFreeParameterBlock\0",
        mpf_ResUtilGetAllProperties => RES_UTIL_GET_ALL_PROPERTIES = b"ResUtilGetAllProperties\0",
        mpf_ResUtilGetBinaryProperty => RES_UTIL_GET_BINARY_PROPERTY = b"ResUtilGetBinaryProperty\0",
        mpf_ResUtilGetBinaryValue => RES_UTIL_GET_BINARY_VALUE = b"ResUtilGetBinaryValue\0",
        mpf_ResUtilGetCoreClusterResources => RES_UTIL_GET_CORE_CLUSTER_RESOURCES = b"ResUtilGetCoreClusterResources\0",
        mpf_ResUtilGetDwordProperty => RES_UTIL_GET_DWORD_PROPERTY = b"ResUtilGetDwordProperty\0",
        mpf_ResUtilGetDwordValue => RES_UTIL_GET_DWORD_VALUE = b"ResUtilGetDwordValue\0",
        mpf_ResUtilGetEnvironmentWithNetName => RES_UTIL_GET_ENVIRONMENT_WITH_NET_NAME = b"ResUtilGetEnvironmentWithNetName\0",
        mpf_ResUtilGetMultiSzProperty => RES_UTIL_GET_MULTI_SZ_PROPERTY = b"ResUtilGetMultiSzProperty\0",
        mpf_ResUtilGetPrivateProperties => RES_UTIL_GET_PRIVATE_PROPERTIES = b"ResUtilGetPrivateProperties\0",
        mpf_ResUtilGetProperties => RES_UTIL_GET_PROPERTIES = b"ResUtilGetProperties\0",
        mpf_ResUtilGetPropertiesToParameterBlock => RES_UTIL_GET_PROPERTIES_TO_PARAMETER_BLOCK = b"ResUtilGetPropertiesToParameterBlock\0",
        mpf_ResUtilGetProperty => RES_UTIL_GET_PROPERTY = b"ResUtilGetProperty\0",
        mpf_ResUtilGetPropertyFormats => RES_UTIL_GET_PROPERTY_FORMATS = b"ResUtilGetPropertyFormats\0",
        mpf_ResUtilGetPropertySize => RES_UTIL_GET_PROPERTY_SIZE = b"ResUtilGetPropertySize\0",
        mpf_ResUtilGetResourceDependency => RES_UTIL_GET_RESOURCE_DEPENDENCY = b"ResUtilGetResourceDependency\0",
        mpf_ResUtilGetResourceDependencyByClass => RES_UTIL_GET_RESOURCE_DEPENDENCY_BY_CLASS = b"ResUtilGetResourceDependencyByClass\0",
        mpf_ResUtilGetResourceDependencyByName => RES_UTIL_GET_RESOURCE_DEPENDENCY_BY_NAME = b"ResUtilGetResourceDependencyByName\0",
        mpf_ResUtilGetResourceDependentIPAddressProps => RES_UTIL_GET_RESOURCE_DEPENDENT_IP_ADDRESS_PROPS = b"ResUtilGetResourceDependentIPAddressProps\0",
        mpf_ResUtilGetResourceName => RES_UTIL_GET_RESOURCE_NAME = b"ResUtilGetResourceName\0",
        mpf_ResUtilGetResourceNameDependency => RES_UTIL_GET_RESOURCE_NAME_DEPENDENCY = b"ResUtilGetResourceNameDependency\0",
        mpf_ResUtilGetSzProperty => RES_UTIL_GET_SZ_PROPERTY = b"ResUtilGetSzProperty\0",
        mpf_ResUtilGetSzValue => RES_UTIL_GET_SZ_VALUE = b"ResUtilGetSzValue\0",
        mpf_ResUtilIsPathValid => RES_UTIL_IS_PATH_VALID = b"ResUtilIsPathValid\0",
        mpf_ResUtilIsResourceClassEqual => RES_UTIL_IS_RESOURCE_CLASS_EQUAL = b"ResUtilIsResourceClassEqual\0",
        mpf_ResUtilPropertyListFromParameterBlock => RES_UTIL_PROPERTY_LIST_FROM_PARAMETER_BLOCK = b"ResUtilPropertyListFromParameterBlock\0",
        mpf_ResUtilResourceTypesEqual => RES_UTIL_RESOURCE_TYPES_EQUAL = b"ResUtilResourceTypesEqual\0",
        mpf_ResUtilResourcesEqual => RES_UTIL_RESOURCES_EQUAL = b"ResUtilResourcesEqual\0",
        mpf_ResUtilSetBinaryValue => RES_UTIL_SET_BINARY_VALUE = b"ResUtilSetBinaryValue\0",
        mpf_ResUtilSetDwordValue => RES_UTIL_SET_DWORD_VALUE = b"ResUtilSetDwordValue\0",
        mpf_ResUtilSetExpandSzValue => RES_UTIL_SET_EXPAND_SZ_VALUE = b"ResUtilSetExpandSzValue\0",
        mpf_ResUtilSetMultiSzValue => RES_UTIL_SET_MULTI_SZ_VALUE = b"ResUtilSetMultiSzValue\0",
        mpf_ResUtilSetPrivatePropertyList => RES_UTIL_SET_PRIVATE_PROPERTY_LIST = b"ResUtilSetPrivatePropertyList\0",
        mpf_ResUtilSetPropertyParameterBlock => RES_UTIL_SET_PROPERTY_PARAMETER_BLOCK = b"ResUtilSetPropertyParameterBlock\0",
        mpf_ResUtilSetPropertyParameterBlockEx => RES_UTIL_SET_PROPERTY_PARAMETER_BLOCK_EX = b"ResUtilSetPropertyParameterBlockEx\0",
        mpf_ResUtilSetPropertyTable => RES_UTIL_SET_PROPERTY_TABLE = b"ResUtilSetPropertyTable\0",
        mpf_ResUtilSetPropertyTableEx => RES_UTIL_SET_PROPERTY_TABLE_EX = b"ResUtilSetPropertyTableEx\0",
        mpf_ResUtilSetResourceServiceEnvironment => RES_UTIL_SET_RESOURCE_SERVICE_ENVIRONMENT = b"ResUtilSetResourceServiceEnvironment\0",
        mpf_ResUtilSetResourceServiceStartParameters => RES_UTIL_SET_RESOURCE_SERVICE_START_PARAMETERS = b"ResUtilSetResourceServiceStartParameters\0",
        mpf_ResUtilSetSzValue => RES_UTIL_SET_SZ_VALUE = b"ResUtilSetSzValue\0",
        mpf_ResUtilSetUnknownProperties => RES_UTIL_SET_UNKNOWN_PROPERTIES = b"ResUtilSetUnknownProperties\0",
        mpf_ResUtilStartResourceService => RES_UTIL_START_RESOURCE_SERVICE = b"ResUtilStartResourceService\0",
        mpf_ResUtilStopResourceService => RES_UTIL_STOP_RESOURCE_SERVICE = b"ResUtilStopResourceService\0",
        mpf_ResUtilStopService => RES_UTIL_STOP_SERVICE = b"ResUtilStopService\0",
        mpf_ResUtilTerminateServiceProcessFromResDll => RES_UTIL_TERMINATE_SERVICE_PROCESS_FROM_RES_DLL = b"ResUtilTerminateServiceProcessFromResDll\0",
        mpf_ResUtilVerifyPrivatePropertyList => RES_UTIL_VERIFY_PRIVATE_PROPERTY_LIST = b"ResUtilVerifyPrivatePropertyList\0",
        mpf_ResUtilVerifyPropertyTable => RES_UTIL_VERIFY_PROPERTY_TABLE = b"ResUtilVerifyPropertyTable\0",
        mpf_ResUtilVerifyResourceService => RES_UTIL_VERIFY_RESOURCE_SERVICE = b"ResUtilVerifyResourceService\0",
        mpf_ResUtilVerifyService => RES_UTIL_VERIFY_SERVICE = b"ResUtilVerifyService\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_resutils_entry(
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
                mpf_resutils_entry;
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
            assert_eq!(&MODULE, b"resutils.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 71);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "ClusWorkerCheckTerminate",
                "ClusWorkerCreate",
                "ClusWorkerStart",
                "ClusWorkerTerminate",
                "ResUtilAddUnknownProperties",
                "ResUtilCreateDirectoryTree",
                "ResUtilDupParameterBlock",
                "ResUtilDupString",
                "ResUtilEnumPrivateProperties",
                "ResUtilEnumProperties",
                "ResUtilEnumResources",
                "ResUtilEnumResourcesEx",
                "ResUtilExpandEnvironmentStrings",
                "ResUtilFindBinaryProperty",
                "ResUtilFindDependentDiskResourceDriveLetter",
                "ResUtilFindDwordProperty",
                "ResUtilFindExpandSzProperty",
                "ResUtilFindExpandedSzProperty",
                "ResUtilFindLongProperty",
                "ResUtilFindMultiSzProperty",
                "ResUtilFindSzProperty",
                "ResUtilFreeEnvironment",
                "ResUtilFreeParameterBlock",
                "ResUtilGetAllProperties",
                "ResUtilGetBinaryProperty",
                "ResUtilGetBinaryValue",
                "ResUtilGetCoreClusterResources",
                "ResUtilGetDwordProperty",
                "ResUtilGetDwordValue",
                "ResUtilGetEnvironmentWithNetName",
                "ResUtilGetMultiSzProperty",
                "ResUtilGetPrivateProperties",
                "ResUtilGetProperties",
                "ResUtilGetPropertiesToParameterBlock",
                "ResUtilGetProperty",
                "ResUtilGetPropertyFormats",
                "ResUtilGetPropertySize",
                "ResUtilGetResourceDependency",
                "ResUtilGetResourceDependencyByClass",
                "ResUtilGetResourceDependencyByName",
                "ResUtilGetResourceDependentIPAddressProps",
                "ResUtilGetResourceName",
                "ResUtilGetResourceNameDependency",
                "ResUtilGetSzProperty",
                "ResUtilGetSzValue",
                "ResUtilIsPathValid",
                "ResUtilIsResourceClassEqual",
                "ResUtilPropertyListFromParameterBlock",
                "ResUtilResourceTypesEqual",
                "ResUtilResourcesEqual",
                "ResUtilSetBinaryValue",
                "ResUtilSetDwordValue",
                "ResUtilSetExpandSzValue",
                "ResUtilSetMultiSzValue",
                "ResUtilSetPrivatePropertyList",
                "ResUtilSetPropertyParameterBlock",
                "ResUtilSetPropertyParameterBlockEx",
                "ResUtilSetPropertyTable",
                "ResUtilSetPropertyTableEx",
                "ResUtilSetResourceServiceEnvironment",
                "ResUtilSetResourceServiceStartParameters",
                "ResUtilSetSzValue",
                "ResUtilSetUnknownProperties",
                "ResUtilStartResourceService",
                "ResUtilStopResourceService",
                "ResUtilStopService",
                "ResUtilTerminateServiceProcessFromResDll",
                "ResUtilVerifyPrivatePropertyList",
                "ResUtilVerifyPropertyTable",
                "ResUtilVerifyResourceService",
                "ResUtilVerifyService",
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
        fn definitions_export_only_seventy_one_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../resutils.def"),
                include_str!("../resutils-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY resutils.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 71);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_resutils_entry"));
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
