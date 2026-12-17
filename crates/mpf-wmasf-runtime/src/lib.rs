//! Native x86/x64 port of Wine 11.22 wmasf.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/wmasf/{Makefile.in,wmasf.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All thirty-five exports are unknown-signature exception stubs. The native builder
//! preserves the pinned --prefer-native flag without marking the DLL builtin.
//! The nonexported entry disables thread notifications on process attach and
//! always returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-wmasf-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 10] = *b"wmasf.dll\0";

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
        mpf_ASFCreateLibrary => ASF_CREATE_LIBRARY = b"ASFCreateLibrary\0",
        mpf_ASFGetHeaderObject => ASF_GET_HEADER_OBJECT = b"ASFGetHeaderObject\0",
        mpf_ASFGetRootObject => ASF_GET_ROOT_OBJECT = b"ASFGetRootObject\0",
        mpf_ASFGetStreamPropertiesObject => ASF_GET_STREAM_PROPERTIES_OBJECT = b"ASFGetStreamPropertiesObject\0",
        mpf_ASFFindHeaderObject => ASF_FIND_HEADER_OBJECT = b"ASFFindHeaderObject\0",
        mpf_ASFFindRootObject => ASF_FIND_ROOT_OBJECT = b"ASFFindRootObject\0",
        mpf_ASFFindStreamPropertiesObject => ASF_FIND_STREAM_PROPERTIES_OBJECT = b"ASFFindStreamPropertiesObject\0",
        mpf_CreateAsfCellPoolAllocator => CREATE_ASF_CELL_POOL_ALLOCATOR = b"CreateAsfCellPoolAllocator\0",
        mpf_ASFCreateIndexMaker => ASF_CREATE_INDEX_MAKER = b"ASFCreateIndexMaker\0",
        mpf_ASFCreateIndexMakerFileSink => ASF_CREATE_INDEX_MAKER_FILE_SINK = b"ASFCreateIndexMakerFileSink\0",
        mpf_ASFAddPresDelta => ASF_ADD_PRES_DELTA = b"ASFAddPresDelta\0",
        mpf_ASFAddSendDelta => ASF_ADD_SEND_DELTA = b"ASFAddSendDelta\0",
        mpf_ASFGUIDFromCodecID => ASFGUID_FROM_CODEC_ID = b"ASFGUIDFromCodecID\0",
        mpf_ASFGUIDToCodecID => ASFGUID_TO_CODEC_ID = b"ASFGUIDToCodecID\0",
        mpf_ASFReadHeaderFromFile => ASF_READ_HEADER_FROM_FILE = b"ASFReadHeaderFromFile\0",
        mpf_ASFCalculatePresDelta => ASF_CALCULATE_PRES_DELTA = b"ASFCalculatePresDelta\0",
        mpf_ASFCreateBitrateTracker => ASF_CREATE_BITRATE_TRACKER = b"ASFCreateBitrateTracker\0",
        mpf_ASFWriteHeaderToFile => ASF_WRITE_HEADER_TO_FILE = b"ASFWriteHeaderToFile\0",
        mpf_ASFCreateIOMonitor => ASF_CREATE_IO_MONITOR = b"ASFCreateIOMonitor\0",
        mpf_ASFGetDataUnitInfo => ASF_GET_DATA_UNIT_INFO = b"ASFGetDataUnitInfo\0",
        mpf_ASFCreateMediaObjectIndexMaker => ASF_CREATE_MEDIA_OBJECT_INDEX_MAKER = b"ASFCreateMediaObjectIndexMaker\0",
        mpf_ASFCreateStreamSelector => ASF_CREATE_STREAM_SELECTOR = b"ASFCreateStreamSelector\0",
        mpf_ASFGetTimeBase => ASF_GET_TIME_BASE = b"ASFGetTimeBase\0",
        mpf_ASFPresDeltaTimeToTime => ASF_PRES_DELTA_TIME_TO_TIME = b"ASFPresDeltaTimeToTime\0",
        mpf_ASFPresDeltaToFull => ASF_PRES_DELTA_TO_FULL = b"ASFPresDeltaToFull\0",
        mpf_ASFPresFullToDelta => ASF_PRES_FULL_TO_DELTA = b"ASFPresFullToDelta\0",
        mpf_ASFPresTimeToSendTime => ASF_PRES_TIME_TO_SEND_TIME = b"ASFPresTimeToSendTime\0",
        mpf_ASFPresTimeToTime => ASF_PRES_TIME_TO_TIME = b"ASFPresTimeToTime\0",
        mpf_ASFReadHeaderFromFileHandle => ASF_READ_HEADER_FROM_FILE_HANDLE = b"ASFReadHeaderFromFileHandle\0",
        mpf_ASFSendTimeToPresTime => ASF_SEND_TIME_TO_PRES_TIME = b"ASFSendTimeToPresTime\0",
        mpf_ASFSendTimeToTime => ASF_SEND_TIME_TO_TIME = b"ASFSendTimeToTime\0",
        mpf_ASFSetDataUnitInfo => ASF_SET_DATA_UNIT_INFO = b"ASFSetDataUnitInfo\0",
        mpf_ASFTimeToPresDeltaTime => ASF_TIME_TO_PRES_DELTA_TIME = b"ASFTimeToPresDeltaTime\0",
        mpf_ASFTimeToPresTime => ASF_TIME_TO_PRES_TIME = b"ASFTimeToPresTime\0",
        mpf_ASFTimeToSendTime => ASF_TIME_TO_SEND_TIME = b"ASFTimeToSendTime\0",
    }

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_wmasf_entry(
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
                mpf_wmasf_entry;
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
            assert_eq!(&MODULE, b"wmasf.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 35);
            for ((symbol, bytes), expected) in STUBS.iter().zip([
                "ASFCreateLibrary",
                "ASFGetHeaderObject",
                "ASFGetRootObject",
                "ASFGetStreamPropertiesObject",
                "ASFFindHeaderObject",
                "ASFFindRootObject",
                "ASFFindStreamPropertiesObject",
                "CreateAsfCellPoolAllocator",
                "ASFCreateIndexMaker",
                "ASFCreateIndexMakerFileSink",
                "ASFAddPresDelta",
                "ASFAddSendDelta",
                "ASFGUIDFromCodecID",
                "ASFGUIDToCodecID",
                "ASFReadHeaderFromFile",
                "ASFCalculatePresDelta",
                "ASFCreateBitrateTracker",
                "ASFWriteHeaderToFile",
                "ASFCreateIOMonitor",
                "ASFGetDataUnitInfo",
                "ASFCreateMediaObjectIndexMaker",
                "ASFCreateStreamSelector",
                "ASFGetTimeBase",
                "ASFPresDeltaTimeToTime",
                "ASFPresDeltaToFull",
                "ASFPresFullToDelta",
                "ASFPresTimeToSendTime",
                "ASFPresTimeToTime",
                "ASFReadHeaderFromFileHandle",
                "ASFSendTimeToPresTime",
                "ASFSendTimeToTime",
                "ASFSetDataUnitInfo",
                "ASFTimeToPresDeltaTime",
                "ASFTimeToPresTime",
                "ASFTimeToSendTime",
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
        fn definitions_export_only_thirty_five_public_unknown_signature_stubs() {
            for definition in [
                include_str!("../wmasf.def"),
                include_str!("../wmasf-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY wmasf.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 35);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_wmasf_entry"));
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
