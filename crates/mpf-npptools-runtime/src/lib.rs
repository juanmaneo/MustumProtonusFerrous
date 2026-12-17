//! Native x86/x64 port of Wine 11.22 npptools.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/npptools/{Makefile.in,npptools.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All sixty exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-npptools-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 13] = *b"npptools.dll\0";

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
        mpf_ClearEventData => CLEAR_EVENT_DATA = b"ClearEventData\0",
        mpf_CreateBlob => CREATE_BLOB = b"CreateBlob\0",
        mpf_CreateNPPInterface => CREATE_NPP_INTERFACE = b"CreateNPPInterface\0",
        mpf_DestroyBlob => DESTROY_BLOB = b"DestroyBlob\0",
        mpf_DestroyNPPBlobTable => DESTROY_NPP_BLOB_TABLE = b"DestroyNPPBlobTable\0",
        mpf_DuplicateBlob => DUPLICATE_BLOB = b"DuplicateBlob\0",
        mpf_FilterNPPBlob => FILTER_NPP_BLOB = b"FilterNPPBlob\0",
        mpf_FindOneOf => FIND_ONE_OF = b"FindOneOf\0",
        mpf_FindUnknownBlobCategories => FIND_UNKNOWN_BLOB_CATEGORIES = b"FindUnknownBlobCategories\0",
        mpf_FindUnknownBlobTags => FIND_UNKNOWN_BLOB_TAGS = b"FindUnknownBlobTags\0",
        mpf_GetBoolFromBlob => GET_BOOL_FROM_BLOB = b"GetBoolFromBlob\0",
        mpf_GetClassIDFromBlob => GET_CLASS_ID_FROM_BLOB = b"GetClassIDFromBlob\0",
        mpf_GetDwordFromBlob => GET_DWORD_FROM_BLOB = b"GetDwordFromBlob\0",
        mpf_GetMacAddressFromBlob => GET_MAC_ADDRESS_FROM_BLOB = b"GetMacAddressFromBlob\0",
        mpf_GetNPPAddressFilterFromBlob => GET_NPP_ADDRESS_FILTER_FROM_BLOB = b"GetNPPAddressFilterFromBlob\0",
        mpf_GetNPPBlobFromUI => GET_NPP_BLOB_FROM_UI = b"GetNPPBlobFromUI\0",
        mpf_GetNPPBlobTable => GET_NPP_BLOB_TABLE = b"GetNPPBlobTable\0",
        mpf_GetNPPEtypeSapFilter => GET_NPP_ETYPE_SAP_FILTER = b"GetNPPEtypeSapFilter\0",
        mpf_GetNPPMacTypeAsNumber => GET_NPP_MAC_TYPE_AS_NUMBER = b"GetNPPMacTypeAsNumber\0",
        mpf_GetNPPPatternFilterFromBlob => GET_NPP_PATTERN_FILTER_FROM_BLOB = b"GetNPPPatternFilterFromBlob\0",
        mpf_GetNPPTriggerFromBlob => GET_NPP_TRIGGER_FROM_BLOB = b"GetNPPTriggerFromBlob\0",
        mpf_GetNetworkInfoFromBlob => GET_NETWORK_INFO_FROM_BLOB = b"GetNetworkInfoFromBlob\0",
        mpf_GetStringFromBlob => GET_STRING_FROM_BLOB = b"GetStringFromBlob\0",
        mpf_GetStringsFromBlob => GET_STRINGS_FROM_BLOB = b"GetStringsFromBlob\0",
        mpf_IsRemoteNPP => IS_REMOTE_NPP = b"IsRemoteNPP\0",
        mpf_LockBlob => LOCK_BLOB = b"LockBlob\0",
        mpf_MarshalBlob => MARSHAL_BLOB = b"MarshalBlob\0",
        mpf_MergeBlob => MERGE_BLOB = b"MergeBlob\0",
        mpf_NmAddUsedEntry => NM_ADD_USED_ENTRY = b"NmAddUsedEntry\0",
        mpf_NmHeapAllocate => NM_HEAP_ALLOCATE = b"NmHeapAllocate\0",
        mpf_NmHeapFree => NM_HEAP_FREE = b"NmHeapFree\0",
        mpf_NmHeapReallocate => NM_HEAP_REALLOCATE = b"NmHeapReallocate\0",
        mpf_NmHeapSetMaxSize => NM_HEAP_SET_MAX_SIZE = b"NmHeapSetMaxSize\0",
        mpf_NmHeapSize => NM_HEAP_SIZE = b"NmHeapSize\0",
        mpf_NmRemoveUsedEntry => NM_REMOVE_USED_ENTRY = b"NmRemoveUsedEntry\0",
        mpf_RaiseNMEvent => RAISE_NM_EVENT = b"RaiseNMEvent\0",
        mpf_ReadBlobFromFile => READ_BLOB_FROM_FILE = b"ReadBlobFromFile\0",
        mpf_RegCreateBlobKey => REG_CREATE_BLOB_KEY = b"RegCreateBlobKey\0",
        mpf_RegOpenBlobKey => REG_OPEN_BLOB_KEY = b"RegOpenBlobKey\0",
        mpf_ReleaseEventSystem => RELEASE_EVENT_SYSTEM = b"ReleaseEventSystem\0",
        mpf_RemoveFromBlob => REMOVE_FROM_BLOB = b"RemoveFromBlob\0",
        mpf_SelectNPPBlobFromTable => SELECT_NPP_BLOB_FROM_TABLE = b"SelectNPPBlobFromTable\0",
        mpf_SendEvent => SEND_EVENT = b"SendEvent\0",
        mpf_SetBoolInBlob => SET_BOOL_IN_BLOB = b"SetBoolInBlob\0",
        mpf_SetClassIDInBlob => SET_CLASS_ID_IN_BLOB = b"SetClassIDInBlob\0",
        mpf_SetDwordInBlob => SET_DWORD_IN_BLOB = b"SetDwordInBlob\0",
        mpf_SetMacAddressInBlob => SET_MAC_ADDRESS_IN_BLOB = b"SetMacAddressInBlob\0",
        mpf_SetNPPAddressFilterInBlob => SET_NPP_ADDRESS_FILTER_IN_BLOB = b"SetNPPAddressFilterInBlob\0",
        mpf_SetNPPEtypeSapFilter => SET_NPP_ETYPE_SAP_FILTER = b"SetNPPEtypeSapFilter\0",
        mpf_SetNPPPatternFilterInBlob => SET_NPP_PATTERN_FILTER_IN_BLOB = b"SetNPPPatternFilterInBlob\0",
        mpf_SetNPPTriggerInBlob => SET_NPP_TRIGGER_IN_BLOB = b"SetNPPTriggerInBlob\0",
        mpf_SetNetworkInfoInBlob => SET_NETWORK_INFO_IN_BLOB = b"SetNetworkInfoInBlob\0",
        mpf_SetStringInBlob => SET_STRING_IN_BLOB = b"SetStringInBlob\0",
        mpf_SubkeyExists => SUBKEY_EXISTS = b"SubkeyExists\0",
        mpf_UnMarshalBlob => UN_MARSHAL_BLOB = b"UnMarshalBlob\0",
        mpf_UnlockBlob => UNLOCK_BLOB = b"UnlockBlob\0",
        mpf_WriteBlobToFile => WRITE_BLOB_TO_FILE = b"WriteBlobToFile\0",
        mpf_WriteCrackedBlobToFile => WRITE_CRACKED_BLOB_TO_FILE = b"WriteCrackedBlobToFile\0",
        mpf_recursiveDeleteKey => RECURSIVE_DELETE_KEY = b"recursiveDeleteKey\0",
        mpf_setKeyAndValue => SET_KEY_AND_VALUE = b"setKeyAndValue\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_npptools_entry(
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
                mpf_npptools_entry;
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
            assert_eq!(&MODULE, b"npptools.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 60);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "ClearEventData",
                "CreateBlob",
                "CreateNPPInterface",
                "DestroyBlob",
                "DestroyNPPBlobTable",
                "DuplicateBlob",
                "FilterNPPBlob",
                "FindOneOf",
                "FindUnknownBlobCategories",
                "FindUnknownBlobTags",
                "GetBoolFromBlob",
                "GetClassIDFromBlob",
                "GetDwordFromBlob",
                "GetMacAddressFromBlob",
                "GetNPPAddressFilterFromBlob",
                "GetNPPBlobFromUI",
                "GetNPPBlobTable",
                "GetNPPEtypeSapFilter",
                "GetNPPMacTypeAsNumber",
                "GetNPPPatternFilterFromBlob",
                "GetNPPTriggerFromBlob",
                "GetNetworkInfoFromBlob",
                "GetStringFromBlob",
                "GetStringsFromBlob",
                "IsRemoteNPP",
                "LockBlob",
                "MarshalBlob",
                "MergeBlob",
                "NmAddUsedEntry",
                "NmHeapAllocate",
                "NmHeapFree",
                "NmHeapReallocate",
                "NmHeapSetMaxSize",
                "NmHeapSize",
                "NmRemoveUsedEntry",
                "RaiseNMEvent",
                "ReadBlobFromFile",
                "RegCreateBlobKey",
                "RegOpenBlobKey",
                "ReleaseEventSystem",
                "RemoveFromBlob",
                "SelectNPPBlobFromTable",
                "SendEvent",
                "SetBoolInBlob",
                "SetClassIDInBlob",
                "SetDwordInBlob",
                "SetMacAddressInBlob",
                "SetNPPAddressFilterInBlob",
                "SetNPPEtypeSapFilter",
                "SetNPPPatternFilterInBlob",
                "SetNPPTriggerInBlob",
                "SetNetworkInfoInBlob",
                "SetStringInBlob",
                "SubkeyExists",
                "UnMarshalBlob",
                "UnlockBlob",
                "WriteBlobToFile",
                "WriteCrackedBlobToFile",
                "recursiveDeleteKey",
                "setKeyAndValue",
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
        fn definitions_export_only_sixty_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../npptools.def"),
                include_str!("../npptools-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY npptools.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 60);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_npptools_entry"));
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
