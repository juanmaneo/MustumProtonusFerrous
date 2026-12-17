//! Native x86/x64 port of Wine 11.22 feclient.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/feclient/{Makefile.in,feclient.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All fifty exports are unknown-signature exception stubs. The native builder
//! preserves ordinary DLL flags: no prefer-native flag or builtin marker.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-feclient-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 13] = *b"feclient.dll\0";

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
        mpf_EfsUtilGetCurrentKey => EFS_UTIL_GET_CURRENT_KEY = b"EfsUtilGetCurrentKey\0",
        mpf_EdpAllowFileAccessForProcess => EDP_ALLOW_FILE_ACCESS_FOR_PROCESS = b"EdpAllowFileAccessForProcess\0",
        mpf_EdpConsumerCredentialCreate => EDP_CONSUMER_CREDENTIAL_CREATE = b"EdpConsumerCredentialCreate\0",
        mpf_EdpConsumerCredentialQuery => EDP_CONSUMER_CREDENTIAL_QUERY = b"EdpConsumerCredentialQuery\0",
        mpf_EdpContainerizeFile => EDP_CONTAINERIZE_FILE = b"EdpContainerizeFile\0",
        mpf_EdpCredentialCreate => EDP_CREDENTIAL_CREATE = b"EdpCredentialCreate\0",
        mpf_EdpCredentialDelete => EDP_CREDENTIAL_DELETE = b"EdpCredentialDelete\0",
        mpf_EdpCredentialExists => EDP_CREDENTIAL_EXISTS = b"EdpCredentialExists\0",
        mpf_EdpCredentialQuery => EDP_CREDENTIAL_QUERY = b"EdpCredentialQuery\0",
        mpf_EdpDecontainerizeFile => EDP_DECONTAINERIZE_FILE = b"EdpDecontainerizeFile\0",
        mpf_EdpDplPolicyEnabledForUser => EDP_DPL_POLICY_ENABLED_FOR_USER = b"EdpDplPolicyEnabledForUser\0",
        mpf_EdpDplStartCredServiceIfDplEnabledForUser => EDP_DPL_START_CRED_SERVICE_IF_DPL_ENABLED_FOR_USER = b"EdpDplStartCredServiceIfDplEnabledForUser\0",
        mpf_EdpDplUpgradePinInfo => EDP_DPL_UPGRADE_PIN_INFO = b"EdpDplUpgradePinInfo\0",
        mpf_EdpDplUpgradeVerifyUser => EDP_DPL_UPGRADE_VERIFY_USER = b"EdpDplUpgradeVerifyUser\0",
        mpf_EdpDplUserCredentialsSet => EDP_DPL_USER_CREDENTIALS_SET = b"EdpDplUserCredentialsSet\0",
        mpf_EdpDplUserUnlockComplete => EDP_DPL_USER_UNLOCK_COMPLETE = b"EdpDplUserUnlockComplete\0",
        mpf_EdpDplUserUnlockStart => EDP_DPL_USER_UNLOCK_START = b"EdpDplUserUnlockStart\0",
        mpf_EdpFree => EDP_FREE = b"EdpFree\0",
        mpf_EdpGetContainerIdentity => EDP_GET_CONTAINER_IDENTITY = b"EdpGetContainerIdentity\0",
        mpf_EdpGetCredServiceState => EDP_GET_CRED_SERVICE_STATE = b"EdpGetCredServiceState\0",
        mpf_EdpIsConsumerDataProtectionEnforced => EDP_IS_CONSUMER_DATA_PROTECTION_ENFORCED = b"EdpIsConsumerDataProtectionEnforced\0",
        mpf_EdpIsConsumerDataProtectionSupported => EDP_IS_CONSUMER_DATA_PROTECTION_SUPPORTED = b"EdpIsConsumerDataProtectionSupported\0",
        mpf_EdpPurgeAppLearningEvents => EDP_PURGE_APP_LEARNING_EVENTS = b"EdpPurgeAppLearningEvents\0",
        mpf_EdpQueryCredServiceInfo => EDP_QUERY_CRED_SERVICE_INFO = b"EdpQueryCredServiceInfo\0",
        mpf_EdpQueryDplEnforcedPolicyOwnerIds => EDP_QUERY_DPL_ENFORCED_POLICY_OWNER_IDS = b"EdpQueryDplEnforcedPolicyOwnerIds\0",
        mpf_EdpQueryRevokedPolicyOwnerIds => EDP_QUERY_REVOKED_POLICY_OWNER_IDS = b"EdpQueryRevokedPolicyOwnerIds\0",
        mpf_EdpRmsClearKeys => EDP_RMS_CLEAR_KEYS = b"EdpRmsClearKeys\0",
        mpf_EdpSetCredServiceInfo => EDP_SET_CRED_SERVICE_INFO = b"EdpSetCredServiceInfo\0",
        mpf_EdpUnprotectFile => EDP_UNPROTECT_FILE = b"EdpUnprotectFile\0",
        mpf_EdpWriteLogSiteLearningEvents => EDP_WRITE_LOG_SITE_LEARNING_EVENTS = b"EdpWriteLogSiteLearningEvents\0",
        mpf_EfsClientCloseFileRaw => EFS_CLIENT_CLOSE_FILE_RAW = b"EfsClientCloseFileRaw\0",
        mpf_EfsClientCopyFileRaw => EFS_CLIENT_COPY_FILE_RAW = b"EfsClientCopyFileRaw\0",
        mpf_EfsClientDecryptFile => EFS_CLIENT_DECRYPT_FILE = b"EfsClientDecryptFile\0",
        mpf_EfsClientDuplicateEncryptionInfo => EFS_CLIENT_DUPLICATE_ENCRYPTION_INFO = b"EfsClientDuplicateEncryptionInfo\0",
        mpf_EfsClientEncryptFileEx => EFS_CLIENT_ENCRYPT_FILE_EX = b"EfsClientEncryptFileEx\0",
        mpf_EfsClientFileEncryptionStatus => EFS_CLIENT_FILE_ENCRYPTION_STATUS = b"EfsClientFileEncryptionStatus\0",
        mpf_EfsClientFreeKeyInfo => EFS_CLIENT_FREE_KEY_INFO = b"EfsClientFreeKeyInfo\0",
        mpf_EfsClientFreeProtectorList => EFS_CLIENT_FREE_PROTECTOR_LIST = b"EfsClientFreeProtectorList\0",
        mpf_EfsClientGetEncryptedFileVersion => EFS_CLIENT_GET_ENCRYPTED_FILE_VERSION = b"EfsClientGetEncryptedFileVersion\0",
        mpf_EfsClientGetKeyInfo => EFS_CLIENT_GET_KEY_INFO = b"EfsClientGetKeyInfo\0",
        mpf_EfsClientOpenFileRaw => EFS_CLIENT_OPEN_FILE_RAW = b"EfsClientOpenFileRaw\0",
        mpf_EfsClientQueryProtectors => EFS_CLIENT_QUERY_PROTECTORS = b"EfsClientQueryProtectors\0",
        mpf_EfsClientReadFileRaw => EFS_CLIENT_READ_FILE_RAW = b"EfsClientReadFileRaw\0",
        mpf_EfsClientWriteFileRaw => EFS_CLIENT_WRITE_FILE_RAW = b"EfsClientWriteFileRaw\0",
        mpf_EfsClientWriteFileWithHeaderRaw => EFS_CLIENT_WRITE_FILE_WITH_HEADER_RAW = b"EfsClientWriteFileWithHeaderRaw\0",
        mpf_EfsReprotectFile => EFS_REPROTECT_FILE = b"EfsReprotectFile\0",
        mpf_FeClientInitialize => FE_CLIENT_INITIALIZE = b"FeClientInitialize\0",
        mpf_GetLockSessionUnwrappedKey => GET_LOCK_SESSION_UNWRAPPED_KEY = b"GetLockSessionUnwrappedKey\0",
        mpf_GetLockSessionWrappedKey => GET_LOCK_SESSION_WRAPPED_KEY = b"GetLockSessionWrappedKey\0",
        mpf_OefsCheckSupport => OEFS_CHECK_SUPPORT = b"OefsCheckSupport\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_feclient_entry(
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
                mpf_feclient_entry;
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
            assert_eq!(&MODULE, b"feclient.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 50);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "EfsUtilGetCurrentKey",
                "EdpAllowFileAccessForProcess",
                "EdpConsumerCredentialCreate",
                "EdpConsumerCredentialQuery",
                "EdpContainerizeFile",
                "EdpCredentialCreate",
                "EdpCredentialDelete",
                "EdpCredentialExists",
                "EdpCredentialQuery",
                "EdpDecontainerizeFile",
                "EdpDplPolicyEnabledForUser",
                "EdpDplStartCredServiceIfDplEnabledForUser",
                "EdpDplUpgradePinInfo",
                "EdpDplUpgradeVerifyUser",
                "EdpDplUserCredentialsSet",
                "EdpDplUserUnlockComplete",
                "EdpDplUserUnlockStart",
                "EdpFree",
                "EdpGetContainerIdentity",
                "EdpGetCredServiceState",
                "EdpIsConsumerDataProtectionEnforced",
                "EdpIsConsumerDataProtectionSupported",
                "EdpPurgeAppLearningEvents",
                "EdpQueryCredServiceInfo",
                "EdpQueryDplEnforcedPolicyOwnerIds",
                "EdpQueryRevokedPolicyOwnerIds",
                "EdpRmsClearKeys",
                "EdpSetCredServiceInfo",
                "EdpUnprotectFile",
                "EdpWriteLogSiteLearningEvents",
                "EfsClientCloseFileRaw",
                "EfsClientCopyFileRaw",
                "EfsClientDecryptFile",
                "EfsClientDuplicateEncryptionInfo",
                "EfsClientEncryptFileEx",
                "EfsClientFileEncryptionStatus",
                "EfsClientFreeKeyInfo",
                "EfsClientFreeProtectorList",
                "EfsClientGetEncryptedFileVersion",
                "EfsClientGetKeyInfo",
                "EfsClientOpenFileRaw",
                "EfsClientQueryProtectors",
                "EfsClientReadFileRaw",
                "EfsClientWriteFileRaw",
                "EfsClientWriteFileWithHeaderRaw",
                "EfsReprotectFile",
                "FeClientInitialize",
                "GetLockSessionUnwrappedKey",
                "GetLockSessionWrappedKey",
                "OefsCheckSupport",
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
        fn definitions_export_only_fifty_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../feclient.def"),
                include_str!("../feclient-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY feclient.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 50);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_feclient_entry"));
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
