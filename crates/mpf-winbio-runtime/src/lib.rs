//! Native x86/x64 port of Wine 11.22 winbio.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/winbio/{Makefile.in,winbio.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All seventy-four exports are unknown-signature exception stubs. The pinned
//! Makefile has no --prefer-native flag, and the native DLL remains unmarked.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-winbio-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 11] = *b"winbio.dll\0";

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
        mpf_WinBioNotifyPasswordChange => WIN_BIO_NOTIFY_PASSWORD_CHANGE = b"WinBioNotifyPasswordChange\0",
        mpf__BioLogonIdentifiedUser => _BIO_LOGON_IDENTIFIED_USER = b"_BioLogonIdentifiedUser\0",
        mpf_WinBioAcquireFocus => WIN_BIO_ACQUIRE_FOCUS = b"WinBioAcquireFocus\0",
        mpf_WinBioAsyncEnumBiometricUnits => WIN_BIO_ASYNC_ENUM_BIOMETRIC_UNITS = b"WinBioAsyncEnumBiometricUnits\0",
        mpf_WinBioAsyncEnumDatabases => WIN_BIO_ASYNC_ENUM_DATABASES = b"WinBioAsyncEnumDatabases\0",
        mpf_WinBioAsyncEnumServiceProviders => WIN_BIO_ASYNC_ENUM_SERVICE_PROVIDERS = b"WinBioAsyncEnumServiceProviders\0",
        mpf_WinBioAsyncMonitorFrameworkChanges => WIN_BIO_ASYNC_MONITOR_FRAMEWORK_CHANGES = b"WinBioAsyncMonitorFrameworkChanges\0",
        mpf_WinBioAsyncOpenFramework => WIN_BIO_ASYNC_OPEN_FRAMEWORK = b"WinBioAsyncOpenFramework\0",
        mpf_WinBioAsyncOpenSession => WIN_BIO_ASYNC_OPEN_SESSION = b"WinBioAsyncOpenSession\0",
        mpf_WinBioCancel => WIN_BIO_CANCEL = b"WinBioCancel\0",
        mpf_WinBioCaptureSample => WIN_BIO_CAPTURE_SAMPLE = b"WinBioCaptureSample\0",
        mpf_WinBioCaptureSampleWithCallback => WIN_BIO_CAPTURE_SAMPLE_WITH_CALLBACK = b"WinBioCaptureSampleWithCallback\0",
        mpf_WinBioCloseFramework => WIN_BIO_CLOSE_FRAMEWORK = b"WinBioCloseFramework\0",
        mpf_WinBioCloseSession => WIN_BIO_CLOSE_SESSION = b"WinBioCloseSession\0",
        mpf_WinBioControlUnit => WIN_BIO_CONTROL_UNIT = b"WinBioControlUnit\0",
        mpf_WinBioControlUnitPrivileged => WIN_BIO_CONTROL_UNIT_PRIVILEGED = b"WinBioControlUnitPrivileged\0",
        mpf_WinBioDeleteTemplate => WIN_BIO_DELETE_TEMPLATE = b"WinBioDeleteTemplate\0",
        mpf_WinBioDiscardTicket => WIN_BIO_DISCARD_TICKET = b"WinBioDiscardTicket\0",
        mpf_WinBioEnrollAuthorize => WIN_BIO_ENROLL_AUTHORIZE = b"WinBioEnrollAuthorize\0",
        mpf_WinBioEnrollBegin => WIN_BIO_ENROLL_BEGIN = b"WinBioEnrollBegin\0",
        mpf_WinBioEnrollCapture => WIN_BIO_ENROLL_CAPTURE = b"WinBioEnrollCapture\0",
        mpf_WinBioEnrollCaptureWithCallback => WIN_BIO_ENROLL_CAPTURE_WITH_CALLBACK = b"WinBioEnrollCaptureWithCallback\0",
        mpf_WinBioEnrollCommit => WIN_BIO_ENROLL_COMMIT = b"WinBioEnrollCommit\0",
        mpf_WinBioEnrollDiscard => WIN_BIO_ENROLL_DISCARD = b"WinBioEnrollDiscard\0",
        mpf_WinBioEnrollRevoke => WIN_BIO_ENROLL_REVOKE = b"WinBioEnrollRevoke\0",
        mpf_WinBioEnrollSelect => WIN_BIO_ENROLL_SELECT = b"WinBioEnrollSelect\0",
        mpf_WinBioEnumBiometricUnits => WIN_BIO_ENUM_BIOMETRIC_UNITS = b"WinBioEnumBiometricUnits\0",
        mpf_WinBioEnumDatabases => WIN_BIO_ENUM_DATABASES = b"WinBioEnumDatabases\0",
        mpf_WinBioEnumEnrollments => WIN_BIO_ENUM_ENROLLMENTS = b"WinBioEnumEnrollments\0",
        mpf_WinBioEnumServiceProviders => WIN_BIO_ENUM_SERVICE_PROVIDERS = b"WinBioEnumServiceProviders\0",
        mpf_WinBioFree => WIN_BIO_FREE = b"WinBioFree\0",
        mpf_WinBioGetCredentialState => WIN_BIO_GET_CREDENTIAL_STATE = b"WinBioGetCredentialState\0",
        mpf_WinBioGetCredentialWithTicket => WIN_BIO_GET_CREDENTIAL_WITH_TICKET = b"WinBioGetCredentialWithTicket\0",
        mpf_WinBioGetDomainLogonSetting => WIN_BIO_GET_DOMAIN_LOGON_SETTING = b"WinBioGetDomainLogonSetting\0",
        mpf_WinBioGetEnabledSetting => WIN_BIO_GET_ENABLED_SETTING = b"WinBioGetEnabledSetting\0",
        mpf_WinBioGetEnrolledFactors => WIN_BIO_GET_ENROLLED_FACTORS = b"WinBioGetEnrolledFactors\0",
        mpf_WinBioGetGestureMetadata => WIN_BIO_GET_GESTURE_METADATA = b"WinBioGetGestureMetadata\0",
        mpf_WinBioGetLastBioUseTime => WIN_BIO_GET_LAST_BIO_USE_TIME = b"WinBioGetLastBioUseTime\0",
        mpf_WinBioGetLogonSetting => WIN_BIO_GET_LOGON_SETTING = b"WinBioGetLogonSetting\0",
        mpf_WinBioGetPolicyProtectionSupport => WIN_BIO_GET_POLICY_PROTECTION_SUPPORT = b"WinBioGetPolicyProtectionSupport\0",
        mpf_WinBioGetProperty => WIN_BIO_GET_PROPERTY = b"WinBioGetProperty\0",
        mpf_WinBioGetProtectionPolicy => WIN_BIO_GET_PROTECTION_POLICY = b"WinBioGetProtectionPolicy\0",
        mpf_WinBioIdentify => WIN_BIO_IDENTIFY = b"WinBioIdentify\0",
        mpf_WinBioIdentifyAndReleaseTicket => WIN_BIO_IDENTIFY_AND_RELEASE_TICKET = b"WinBioIdentifyAndReleaseTicket\0",
        mpf_WinBioIdentifyWithCallback => WIN_BIO_IDENTIFY_WITH_CALLBACK = b"WinBioIdentifyWithCallback\0",
        mpf_WinBioLocateSensor => WIN_BIO_LOCATE_SENSOR = b"WinBioLocateSensor\0",
        mpf_WinBioLocateSensorWithCallback => WIN_BIO_LOCATE_SENSOR_WITH_CALLBACK = b"WinBioLocateSensorWithCallback\0",
        mpf_WinBioLockUnit => WIN_BIO_LOCK_UNIT = b"WinBioLockUnit\0",
        mpf_WinBioLogonIdentifiedUser => WIN_BIO_LOGON_IDENTIFIED_USER = b"WinBioLogonIdentifiedUser\0",
        mpf_WinBioMonitorPresence => WIN_BIO_MONITOR_PRESENCE = b"WinBioMonitorPresence\0",
        mpf_WinBioNgcAuthorizeEnrollment => WIN_BIO_NGC_AUTHORIZE_ENROLLMENT = b"WinBioNgcAuthorizeEnrollment\0",
        mpf_WinBioNgcCloseAuthorizationSession => WIN_BIO_NGC_CLOSE_AUTHORIZATION_SESSION = b"WinBioNgcCloseAuthorizationSession\0",
        mpf_WinBioNgcGetAuthorizationWithTicket => WIN_BIO_NGC_GET_AUTHORIZATION_WITH_TICKET = b"WinBioNgcGetAuthorizationWithTicket\0",
        mpf_WinBioNgcOpenAuthorizationSession => WIN_BIO_NGC_OPEN_AUTHORIZATION_SESSION = b"WinBioNgcOpenAuthorizationSession\0",
        mpf_WinBioOpenSession => WIN_BIO_OPEN_SESSION = b"WinBioOpenSession\0",
        mpf_WinBioProtectData => WIN_BIO_PROTECT_DATA = b"WinBioProtectData\0",
        mpf_WinBioProtectDataWithPolicy => WIN_BIO_PROTECT_DATA_WITH_POLICY = b"WinBioProtectDataWithPolicy\0",
        mpf_WinBioRegisterEventMonitor => WIN_BIO_REGISTER_EVENT_MONITOR = b"WinBioRegisterEventMonitor\0",
        mpf_WinBioRegisterServiceMonitor => WIN_BIO_REGISTER_SERVICE_MONITOR = b"WinBioRegisterServiceMonitor\0",
        mpf_WinBioReleaseFocus => WIN_BIO_RELEASE_FOCUS = b"WinBioReleaseFocus\0",
        mpf_WinBioRemoveAllCredentials => WIN_BIO_REMOVE_ALL_CREDENTIALS = b"WinBioRemoveAllCredentials\0",
        mpf_WinBioRemoveAllDomainCredentials => WIN_BIO_REMOVE_ALL_DOMAIN_CREDENTIALS = b"WinBioRemoveAllDomainCredentials\0",
        mpf_WinBioRemoveCredential => WIN_BIO_REMOVE_CREDENTIAL = b"WinBioRemoveCredential\0",
        mpf_WinBioSetCredential => WIN_BIO_SET_CREDENTIAL = b"WinBioSetCredential\0",
        mpf_WinBioSetMSACredential => WIN_BIO_SET_MSA_CREDENTIAL = b"WinBioSetMSACredential\0",
        mpf_WinBioSetProperty => WIN_BIO_SET_PROPERTY = b"WinBioSetProperty\0",
        mpf_WinBioUnlockUnit => WIN_BIO_UNLOCK_UNIT = b"WinBioUnlockUnit\0",
        mpf_WinBioUnprotectData => WIN_BIO_UNPROTECT_DATA = b"WinBioUnprotectData\0",
        mpf_WinBioUnregisterEventMonitor => WIN_BIO_UNREGISTER_EVENT_MONITOR = b"WinBioUnregisterEventMonitor\0",
        mpf_WinBioUnregisterServiceMonitor => WIN_BIO_UNREGISTER_SERVICE_MONITOR = b"WinBioUnregisterServiceMonitor\0",
        mpf_WinBioVerify => WIN_BIO_VERIFY = b"WinBioVerify\0",
        mpf_WinBioVerifyAndReleaseTicket => WIN_BIO_VERIFY_AND_RELEASE_TICKET = b"WinBioVerifyAndReleaseTicket\0",
        mpf_WinBioVerifyWithCallback => WIN_BIO_VERIFY_WITH_CALLBACK = b"WinBioVerifyWithCallback\0",
        mpf_WinBioWait => WIN_BIO_WAIT = b"WinBioWait\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_winbio_entry(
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
                mpf_winbio_entry;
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
            assert_eq!(&MODULE, b"winbio.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 74);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "WinBioNotifyPasswordChange",
                "_BioLogonIdentifiedUser",
                "WinBioAcquireFocus",
                "WinBioAsyncEnumBiometricUnits",
                "WinBioAsyncEnumDatabases",
                "WinBioAsyncEnumServiceProviders",
                "WinBioAsyncMonitorFrameworkChanges",
                "WinBioAsyncOpenFramework",
                "WinBioAsyncOpenSession",
                "WinBioCancel",
                "WinBioCaptureSample",
                "WinBioCaptureSampleWithCallback",
                "WinBioCloseFramework",
                "WinBioCloseSession",
                "WinBioControlUnit",
                "WinBioControlUnitPrivileged",
                "WinBioDeleteTemplate",
                "WinBioDiscardTicket",
                "WinBioEnrollAuthorize",
                "WinBioEnrollBegin",
                "WinBioEnrollCapture",
                "WinBioEnrollCaptureWithCallback",
                "WinBioEnrollCommit",
                "WinBioEnrollDiscard",
                "WinBioEnrollRevoke",
                "WinBioEnrollSelect",
                "WinBioEnumBiometricUnits",
                "WinBioEnumDatabases",
                "WinBioEnumEnrollments",
                "WinBioEnumServiceProviders",
                "WinBioFree",
                "WinBioGetCredentialState",
                "WinBioGetCredentialWithTicket",
                "WinBioGetDomainLogonSetting",
                "WinBioGetEnabledSetting",
                "WinBioGetEnrolledFactors",
                "WinBioGetGestureMetadata",
                "WinBioGetLastBioUseTime",
                "WinBioGetLogonSetting",
                "WinBioGetPolicyProtectionSupport",
                "WinBioGetProperty",
                "WinBioGetProtectionPolicy",
                "WinBioIdentify",
                "WinBioIdentifyAndReleaseTicket",
                "WinBioIdentifyWithCallback",
                "WinBioLocateSensor",
                "WinBioLocateSensorWithCallback",
                "WinBioLockUnit",
                "WinBioLogonIdentifiedUser",
                "WinBioMonitorPresence",
                "WinBioNgcAuthorizeEnrollment",
                "WinBioNgcCloseAuthorizationSession",
                "WinBioNgcGetAuthorizationWithTicket",
                "WinBioNgcOpenAuthorizationSession",
                "WinBioOpenSession",
                "WinBioProtectData",
                "WinBioProtectDataWithPolicy",
                "WinBioRegisterEventMonitor",
                "WinBioRegisterServiceMonitor",
                "WinBioReleaseFocus",
                "WinBioRemoveAllCredentials",
                "WinBioRemoveAllDomainCredentials",
                "WinBioRemoveCredential",
                "WinBioSetCredential",
                "WinBioSetMSACredential",
                "WinBioSetProperty",
                "WinBioUnlockUnit",
                "WinBioUnprotectData",
                "WinBioUnregisterEventMonitor",
                "WinBioUnregisterServiceMonitor",
                "WinBioVerify",
                "WinBioVerifyAndReleaseTicket",
                "WinBioVerifyWithCallback",
                "WinBioWait",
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
        fn definitions_export_only_seventy_four_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../winbio.def"),
                include_str!("../winbio-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY winbio.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 74);
                // Explicit ordinal 2 is a named export, not NONAME. The C-ABI
                // implementation prefix keeps its leading underscore unambiguous.
                assert_eq!(
                    rows[0],
                    "WinBioNotifyPasswordChange=mpf_WinBioNotifyPasswordChange @1"
                );
                assert_eq!(
                    rows[1],
                    "_BioLogonIdentifiedUser=mpf__BioLogonIdentifiedUser @2"
                );
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_winbio_entry"));
                assert!(!definition.contains("PRIVATE"));
                assert!(!definition.contains("NONAME"));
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
