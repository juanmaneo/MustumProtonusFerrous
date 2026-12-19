//! Native x86/x64 port of Wine 11.22 d3d8thk.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/d3d8thk/{Makefile.in,d3d8thk.spec},
//! with libs/winecrt0/{dll_main.c,stub.c} supplying its entry and stub behavior.
//!
//! All 56 exports are unknown-signature exception stubs; Wine has no functional
//! Direct3D thunk implementation at this pin. The native builder rejects Wine's
//! prefer-native bit, absent from the pinned Makefile, and builtin markers. The
//! source-owned version resource is compiled separately from d3d8thk.rc. The
//! nonexported entry disables thread notifications on process attach and always
//! returns TRUE. No logger, allocator, TLS or CRT initialization is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-d3d8thk-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 12] = *b"d3d8thk.dll\0";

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
        mpf_OsThunkD3dContextCreate => FUNCTION_1 = b"OsThunkD3dContextCreate\0",
        mpf_OsThunkD3dContextDestroy => FUNCTION_2 = b"OsThunkD3dContextDestroy\0",
        mpf_OsThunkD3dContextDestroyAll => FUNCTION_3 = b"OsThunkD3dContextDestroyAll\0",
        mpf_OsThunkD3dDrawPrimitives2 => FUNCTION_4 = b"OsThunkD3dDrawPrimitives2\0",
        mpf_OsThunkD3dValidateTextureStageState => FUNCTION_5 = b"OsThunkD3dValidateTextureStageState\0",
        mpf_OsThunkDdAddAttachedSurface => FUNCTION_6 = b"OsThunkDdAddAttachedSurface\0",
        mpf_OsThunkDdAlphaBlt => FUNCTION_7 = b"OsThunkDdAlphaBlt\0",
        mpf_OsThunkDdAttachSurface => FUNCTION_8 = b"OsThunkDdAttachSurface\0",
        mpf_OsThunkDdBeginMoCompFrame => FUNCTION_9 = b"OsThunkDdBeginMoCompFrame\0",
        mpf_OsThunkDdBlt => FUNCTION_10 = b"OsThunkDdBlt\0",
        mpf_OsThunkDdCanCreateD3DBuffer => FUNCTION_11 = b"OsThunkDdCanCreateD3DBuffer\0",
        mpf_OsThunkDdCanCreateSurface => FUNCTION_12 = b"OsThunkDdCanCreateSurface\0",
        mpf_OsThunkDdColorControl => FUNCTION_13 = b"OsThunkDdColorControl\0",
        mpf_OsThunkDdCreateD3DBuffer => FUNCTION_14 = b"OsThunkDdCreateD3DBuffer\0",
        mpf_OsThunkDdCreateDirectDrawObject => FUNCTION_15 = b"OsThunkDdCreateDirectDrawObject\0",
        mpf_OsThunkDdCreateMoComp => FUNCTION_16 = b"OsThunkDdCreateMoComp\0",
        mpf_OsThunkDdCreateSurface => FUNCTION_17 = b"OsThunkDdCreateSurface\0",
        mpf_OsThunkDdCreateSurfaceEx => FUNCTION_18 = b"OsThunkDdCreateSurfaceEx\0",
        mpf_OsThunkDdCreateSurfaceObject => FUNCTION_19 = b"OsThunkDdCreateSurfaceObject\0",
        mpf_OsThunkDdDeleteDirectDrawObject => FUNCTION_20 = b"OsThunkDdDeleteDirectDrawObject\0",
        mpf_OsThunkDdDeleteSurfaceObject => FUNCTION_21 = b"OsThunkDdDeleteSurfaceObject\0",
        mpf_OsThunkDdDestroyD3DBuffer => FUNCTION_22 = b"OsThunkDdDestroyD3DBuffer\0",
        mpf_OsThunkDdDestroyMoComp => FUNCTION_23 = b"OsThunkDdDestroyMoComp\0",
        mpf_OsThunkDdDestroySurface => FUNCTION_24 = b"OsThunkDdDestroySurface\0",
        mpf_OsThunkDdEndMoCompFrame => FUNCTION_25 = b"OsThunkDdEndMoCompFrame\0",
        mpf_OsThunkDdFlip => FUNCTION_26 = b"OsThunkDdFlip\0",
        mpf_OsThunkDdFlipToGDISurface => FUNCTION_27 = b"OsThunkDdFlipToGDISurface\0",
        mpf_OsThunkDdGetAvailDriverMemory => FUNCTION_28 = b"OsThunkDdGetAvailDriverMemory\0",
        mpf_OsThunkDdGetBltStatus => FUNCTION_29 = b"OsThunkDdGetBltStatus\0",
        mpf_OsThunkDdGetDC => FUNCTION_30 = b"OsThunkDdGetDC\0",
        mpf_OsThunkDdGetDriverInfo => FUNCTION_31 = b"OsThunkDdGetDriverInfo\0",
        mpf_OsThunkDdGetDriverState => FUNCTION_32 = b"OsThunkDdGetDriverState\0",
        mpf_OsThunkDdGetDxHandle => FUNCTION_33 = b"OsThunkDdGetDxHandle\0",
        mpf_OsThunkDdGetFlipStatus => FUNCTION_34 = b"OsThunkDdGetFlipStatus\0",
        mpf_OsThunkDdGetInternalMoCompInfo => FUNCTION_35 = b"OsThunkDdGetInternalMoCompInfo\0",
        mpf_OsThunkDdGetMoCompBuffInfo => FUNCTION_36 = b"OsThunkDdGetMoCompBuffInfo\0",
        mpf_OsThunkDdGetMoCompFormats => FUNCTION_37 = b"OsThunkDdGetMoCompFormats\0",
        mpf_OsThunkDdGetMoCompGuids => FUNCTION_38 = b"OsThunkDdGetMoCompGuids\0",
        mpf_OsThunkDdGetScanLine => FUNCTION_39 = b"OsThunkDdGetScanLine\0",
        mpf_OsThunkDdLock => FUNCTION_40 = b"OsThunkDdLock\0",
        mpf_OsThunkDdLockD3D => FUNCTION_41 = b"OsThunkDdLockD3D\0",
        mpf_OsThunkDdQueryDirectDrawObject => FUNCTION_42 = b"OsThunkDdQueryDirectDrawObject\0",
        mpf_OsThunkDdQueryMoCompStatus => FUNCTION_43 = b"OsThunkDdQueryMoCompStatus\0",
        mpf_OsThunkDdReenableDirectDrawObject => FUNCTION_44 = b"OsThunkDdReenableDirectDrawObject\0",
        mpf_OsThunkDdReleaseDC => FUNCTION_45 = b"OsThunkDdReleaseDC\0",
        mpf_OsThunkDdRenderMoComp => FUNCTION_46 = b"OsThunkDdRenderMoComp\0",
        mpf_OsThunkDdResetVisrgn => FUNCTION_47 = b"OsThunkDdResetVisrgn\0",
        mpf_OsThunkDdSetColorKey => FUNCTION_48 = b"OsThunkDdSetColorKey\0",
        mpf_OsThunkDdSetExclusiveMode => FUNCTION_49 = b"OsThunkDdSetExclusiveMode\0",
        mpf_OsThunkDdSetGammaRamp => FUNCTION_50 = b"OsThunkDdSetGammaRamp\0",
        mpf_OsThunkDdSetOverlayPosition => FUNCTION_51 = b"OsThunkDdSetOverlayPosition\0",
        mpf_OsThunkDdUnattachSurface => FUNCTION_52 = b"OsThunkDdUnattachSurface\0",
        mpf_OsThunkDdUnlock => FUNCTION_53 = b"OsThunkDdUnlock\0",
        mpf_OsThunkDdUnlockD3D => FUNCTION_54 = b"OsThunkDdUnlockD3D\0",
        mpf_OsThunkDdUpdateOverlay => FUNCTION_55 = b"OsThunkDdUpdateOverlay\0",
        mpf_OsThunkDdWaitForVerticalBlank => FUNCTION_56 = b"OsThunkDdWaitForVerticalBlank\0",
    }

    #[cfg(test)]
    const EXPORTS: [&str; 56] = [
        "OsThunkD3dContextCreate",
        "OsThunkD3dContextDestroy",
        "OsThunkD3dContextDestroyAll",
        "OsThunkD3dDrawPrimitives2",
        "OsThunkD3dValidateTextureStageState",
        "OsThunkDdAddAttachedSurface",
        "OsThunkDdAlphaBlt",
        "OsThunkDdAttachSurface",
        "OsThunkDdBeginMoCompFrame",
        "OsThunkDdBlt",
        "OsThunkDdCanCreateD3DBuffer",
        "OsThunkDdCanCreateSurface",
        "OsThunkDdColorControl",
        "OsThunkDdCreateD3DBuffer",
        "OsThunkDdCreateDirectDrawObject",
        "OsThunkDdCreateMoComp",
        "OsThunkDdCreateSurface",
        "OsThunkDdCreateSurfaceEx",
        "OsThunkDdCreateSurfaceObject",
        "OsThunkDdDeleteDirectDrawObject",
        "OsThunkDdDeleteSurfaceObject",
        "OsThunkDdDestroyD3DBuffer",
        "OsThunkDdDestroyMoComp",
        "OsThunkDdDestroySurface",
        "OsThunkDdEndMoCompFrame",
        "OsThunkDdFlip",
        "OsThunkDdFlipToGDISurface",
        "OsThunkDdGetAvailDriverMemory",
        "OsThunkDdGetBltStatus",
        "OsThunkDdGetDC",
        "OsThunkDdGetDriverInfo",
        "OsThunkDdGetDriverState",
        "OsThunkDdGetDxHandle",
        "OsThunkDdGetFlipStatus",
        "OsThunkDdGetInternalMoCompInfo",
        "OsThunkDdGetMoCompBuffInfo",
        "OsThunkDdGetMoCompFormats",
        "OsThunkDdGetMoCompGuids",
        "OsThunkDdGetScanLine",
        "OsThunkDdLock",
        "OsThunkDdLockD3D",
        "OsThunkDdQueryDirectDrawObject",
        "OsThunkDdQueryMoCompStatus",
        "OsThunkDdReenableDirectDrawObject",
        "OsThunkDdReleaseDC",
        "OsThunkDdRenderMoComp",
        "OsThunkDdResetVisrgn",
        "OsThunkDdSetColorKey",
        "OsThunkDdSetExclusiveMode",
        "OsThunkDdSetGammaRamp",
        "OsThunkDdSetOverlayPosition",
        "OsThunkDdUnattachSurface",
        "OsThunkDdUnlock",
        "OsThunkDdUnlockD3D",
        "OsThunkDdUpdateOverlay",
        "OsThunkDdWaitForVerticalBlank",
    ];

    /// Nonexported default winecrt0 `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_d3d8thk_entry(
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
                mpf_d3d8thk_entry;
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
        fn all_56_stub_payloads_have_exact_persistent_module_and_function_strings() {
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(&MODULE, b"d3d8thk.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 56);
            assert_eq!(EXPORTS.len(), 56);
            for ((symbol, bytes), expected) in STUBS.iter().zip(EXPORTS) {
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
        fn definitions_export_only_56_public_unknown_signature_stubs_in_spec_order() {
            let mut sorted = EXPORTS;
            sorted.sort_unstable();
            assert_eq!(
                EXPORTS, sorted,
                "the pinned spec is already in PE name order"
            );
            for definition in [
                include_str!("../d3d8thk.def"),
                include_str!("../d3d8thk-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY d3d8thk.dll"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 56);
                for (index, (row, expected)) in rows.iter().zip(EXPORTS).enumerate() {
                    assert_eq!(*row, format!("{expected}=mpf_{expected} @{}", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_d3d8thk_entry"));
                assert!(!definition.contains("PRIVATE"));
                assert!(!definition.contains("DATA"));
                assert!(!definition.contains("NONAME"));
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
