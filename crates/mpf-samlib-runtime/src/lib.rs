//! Native x86/x64 port of Wine 11.22 samlib.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/samlib/{Makefile.in,samlib.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All sixty-five exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-samlib-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 11] = *b"samlib.dll\0";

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
        mpf_SamAddMemberToAlias => SAM_ADD_MEMBER_TO_ALIAS = b"SamAddMemberToAlias\0",
        mpf_SamAddMemberToGroup => SAM_ADD_MEMBER_TO_GROUP = b"SamAddMemberToGroup\0",
        mpf_SamAddMultipleMembersToAlias => SAM_ADD_MULTIPLE_MEMBERS_TO_ALIAS = b"SamAddMultipleMembersToAlias\0",
        mpf_SamChangePasswordUser2 => SAM_CHANGE_PASSWORD_USER2 = b"SamChangePasswordUser2\0",
        mpf_SamChangePasswordUser3 => SAM_CHANGE_PASSWORD_USER3 = b"SamChangePasswordUser3\0",
        mpf_SamChangePasswordUser => SAM_CHANGE_PASSWORD_USER = b"SamChangePasswordUser\0",
        mpf_SamCloseHandle => SAM_CLOSE_HANDLE = b"SamCloseHandle\0",
        mpf_SamConnect => SAM_CONNECT = b"SamConnect\0",
        mpf_SamConnectWithCreds => SAM_CONNECT_WITH_CREDS = b"SamConnectWithCreds\0",
        mpf_SamCreateAliasInDomain => SAM_CREATE_ALIAS_IN_DOMAIN = b"SamCreateAliasInDomain\0",
        mpf_SamCreateGroupInDomain => SAM_CREATE_GROUP_IN_DOMAIN = b"SamCreateGroupInDomain\0",
        mpf_SamCreateUser2InDomain => SAM_CREATE_USER2_IN_DOMAIN = b"SamCreateUser2InDomain\0",
        mpf_SamCreateUserInDomain => SAM_CREATE_USER_IN_DOMAIN = b"SamCreateUserInDomain\0",
        mpf_SamDeleteAlias => SAM_DELETE_ALIAS = b"SamDeleteAlias\0",
        mpf_SamDeleteGroup => SAM_DELETE_GROUP = b"SamDeleteGroup\0",
        mpf_SamDeleteUser => SAM_DELETE_USER = b"SamDeleteUser\0",
        mpf_SamEnumerateAliasesInDomain => SAM_ENUMERATE_ALIASES_IN_DOMAIN = b"SamEnumerateAliasesInDomain\0",
        mpf_SamEnumerateDomainsInSamServer => SAM_ENUMERATE_DOMAINS_IN_SAM_SERVER = b"SamEnumerateDomainsInSamServer\0",
        mpf_SamEnumerateGroupsInDomain => SAM_ENUMERATE_GROUPS_IN_DOMAIN = b"SamEnumerateGroupsInDomain\0",
        mpf_SamEnumerateUsersInDomain => SAM_ENUMERATE_USERS_IN_DOMAIN = b"SamEnumerateUsersInDomain\0",
        mpf_SamFreeMemory => SAM_FREE_MEMORY = b"SamFreeMemory\0",
        mpf_SamGetAliasMembership => SAM_GET_ALIAS_MEMBERSHIP = b"SamGetAliasMembership\0",
        mpf_SamGetCompatibilityMode => SAM_GET_COMPATIBILITY_MODE = b"SamGetCompatibilityMode\0",
        mpf_SamGetDisplayEnumerationIndex => SAM_GET_DISPLAY_ENUMERATION_INDEX = b"SamGetDisplayEnumerationIndex\0",
        mpf_SamGetGroupsForUser => SAM_GET_GROUPS_FOR_USER = b"SamGetGroupsForUser\0",
        mpf_SamGetMembersInAlias => SAM_GET_MEMBERS_IN_ALIAS = b"SamGetMembersInAlias\0",
        mpf_SamGetMembersInGroup => SAM_GET_MEMBERS_IN_GROUP = b"SamGetMembersInGroup\0",
        mpf_SamLookupDomainInSamServer => SAM_LOOKUP_DOMAIN_IN_SAM_SERVER = b"SamLookupDomainInSamServer\0",
        mpf_SamLookupIdsInDomain => SAM_LOOKUP_IDS_IN_DOMAIN = b"SamLookupIdsInDomain\0",
        mpf_SamLookupNamesInDomain => SAM_LOOKUP_NAMES_IN_DOMAIN = b"SamLookupNamesInDomain\0",
        mpf_SamOpenAlias => SAM_OPEN_ALIAS = b"SamOpenAlias\0",
        mpf_SamOpenDomain => SAM_OPEN_DOMAIN = b"SamOpenDomain\0",
        mpf_SamOpenGroup => SAM_OPEN_GROUP = b"SamOpenGroup\0",
        mpf_SamOpenUser => SAM_OPEN_USER = b"SamOpenUser\0",
        mpf_SamQueryDisplayInformation => SAM_QUERY_DISPLAY_INFORMATION = b"SamQueryDisplayInformation\0",
        mpf_SamQueryInformationAlias => SAM_QUERY_INFORMATION_ALIAS = b"SamQueryInformationAlias\0",
        mpf_SamQueryInformationDomain => SAM_QUERY_INFORMATION_DOMAIN = b"SamQueryInformationDomain\0",
        mpf_SamQueryInformationGroup => SAM_QUERY_INFORMATION_GROUP = b"SamQueryInformationGroup\0",
        mpf_SamQueryInformationUser => SAM_QUERY_INFORMATION_USER = b"SamQueryInformationUser\0",
        mpf_SamQuerySecurityObject => SAM_QUERY_SECURITY_OBJECT = b"SamQuerySecurityObject\0",
        mpf_SamRemoveMemberFromAlias => SAM_REMOVE_MEMBER_FROM_ALIAS = b"SamRemoveMemberFromAlias\0",
        mpf_SamRemoveMemberFromForeignDomain => SAM_REMOVE_MEMBER_FROM_FOREIGN_DOMAIN = b"SamRemoveMemberFromForeignDomain\0",
        mpf_SamRemoveMemberFromGroup => SAM_REMOVE_MEMBER_FROM_GROUP = b"SamRemoveMemberFromGroup\0",
        mpf_SamRemoveMultipleMembersFromAlias => SAM_REMOVE_MULTIPLE_MEMBERS_FROM_ALIAS = b"SamRemoveMultipleMembersFromAlias\0",
        mpf_SamRidToSid => SAM_RID_TO_SID = b"SamRidToSid\0",
        mpf_SamSetInformationAlias => SAM_SET_INFORMATION_ALIAS = b"SamSetInformationAlias\0",
        mpf_SamSetInformationDomain => SAM_SET_INFORMATION_DOMAIN = b"SamSetInformationDomain\0",
        mpf_SamSetInformationGroup => SAM_SET_INFORMATION_GROUP = b"SamSetInformationGroup\0",
        mpf_SamSetInformationUser => SAM_SET_INFORMATION_USER = b"SamSetInformationUser\0",
        mpf_SamSetMemberAttributesOfGroup => SAM_SET_MEMBER_ATTRIBUTES_OF_GROUP = b"SamSetMemberAttributesOfGroup\0",
        mpf_SamSetSecurityObject => SAM_SET_SECURITY_OBJECT = b"SamSetSecurityObject\0",
        mpf_SamShutdownSamServer => SAM_SHUTDOWN_SAM_SERVER = b"SamShutdownSamServer\0",
        mpf_SamTestPrivateFunctionsDomain => SAM_TEST_PRIVATE_FUNCTIONS_DOMAIN = b"SamTestPrivateFunctionsDomain\0",
        mpf_SamTestPrivateFunctionsUser => SAM_TEST_PRIVATE_FUNCTIONS_USER = b"SamTestPrivateFunctionsUser\0",
        mpf_SamiChangeKeys => SAMI_CHANGE_KEYS = b"SamiChangeKeys\0",
        mpf_SamiChangePasswordUser2 => SAMI_CHANGE_PASSWORD_USER2 = b"SamiChangePasswordUser2\0",
        mpf_SamiChangePasswordUser3 => SAMI_CHANGE_PASSWORD_USER3 = b"SamiChangePasswordUser3\0",
        mpf_SamiChangePasswordUser => SAMI_CHANGE_PASSWORD_USER = b"SamiChangePasswordUser\0",
        mpf_SamiEncryptPasswords => SAMI_ENCRYPT_PASSWORDS = b"SamiEncryptPasswords\0",
        mpf_SamiGetBootKeyInformation => SAMI_GET_BOOT_KEY_INFORMATION = b"SamiGetBootKeyInformation\0",
        mpf_SamiLmChangePasswordUser => SAMI_LM_CHANGE_PASSWORD_USER = b"SamiLmChangePasswordUser\0",
        mpf_SamiOemChangePasswordUser2 => SAMI_OEM_CHANGE_PASSWORD_USER2 = b"SamiOemChangePasswordUser2\0",
        mpf_SamiSetBootKeyInformation => SAMI_SET_BOOT_KEY_INFORMATION = b"SamiSetBootKeyInformation\0",
        mpf_SamiSetDSRMPassword => SAMI_SET_DSRM_PASSWORD = b"SamiSetDSRMPassword\0",
        mpf_SamiSetDSRMPasswordOWF => SAMI_SET_DSRM_PASSWORD_OWF = b"SamiSetDSRMPasswordOWF\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_samlib_entry(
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
                mpf_samlib_entry;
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
            assert_eq!(&MODULE, b"samlib.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 65);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "SamAddMemberToAlias",
                "SamAddMemberToGroup",
                "SamAddMultipleMembersToAlias",
                "SamChangePasswordUser2",
                "SamChangePasswordUser3",
                "SamChangePasswordUser",
                "SamCloseHandle",
                "SamConnect",
                "SamConnectWithCreds",
                "SamCreateAliasInDomain",
                "SamCreateGroupInDomain",
                "SamCreateUser2InDomain",
                "SamCreateUserInDomain",
                "SamDeleteAlias",
                "SamDeleteGroup",
                "SamDeleteUser",
                "SamEnumerateAliasesInDomain",
                "SamEnumerateDomainsInSamServer",
                "SamEnumerateGroupsInDomain",
                "SamEnumerateUsersInDomain",
                "SamFreeMemory",
                "SamGetAliasMembership",
                "SamGetCompatibilityMode",
                "SamGetDisplayEnumerationIndex",
                "SamGetGroupsForUser",
                "SamGetMembersInAlias",
                "SamGetMembersInGroup",
                "SamLookupDomainInSamServer",
                "SamLookupIdsInDomain",
                "SamLookupNamesInDomain",
                "SamOpenAlias",
                "SamOpenDomain",
                "SamOpenGroup",
                "SamOpenUser",
                "SamQueryDisplayInformation",
                "SamQueryInformationAlias",
                "SamQueryInformationDomain",
                "SamQueryInformationGroup",
                "SamQueryInformationUser",
                "SamQuerySecurityObject",
                "SamRemoveMemberFromAlias",
                "SamRemoveMemberFromForeignDomain",
                "SamRemoveMemberFromGroup",
                "SamRemoveMultipleMembersFromAlias",
                "SamRidToSid",
                "SamSetInformationAlias",
                "SamSetInformationDomain",
                "SamSetInformationGroup",
                "SamSetInformationUser",
                "SamSetMemberAttributesOfGroup",
                "SamSetSecurityObject",
                "SamShutdownSamServer",
                "SamTestPrivateFunctionsDomain",
                "SamTestPrivateFunctionsUser",
                "SamiChangeKeys",
                "SamiChangePasswordUser2",
                "SamiChangePasswordUser3",
                "SamiChangePasswordUser",
                "SamiEncryptPasswords",
                "SamiGetBootKeyInformation",
                "SamiLmChangePasswordUser",
                "SamiOemChangePasswordUser2",
                "SamiSetBootKeyInformation",
                "SamiSetDSRMPassword",
                "SamiSetDSRMPasswordOWF",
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
        fn definitions_export_only_sixty_five_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../samlib.def"),
                include_str!("../samlib-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY samlib.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 65);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_samlib_entry"));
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
