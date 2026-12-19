//! Native i686 port of Wine 11.22 d3dim.dll, pinned at
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583: dlls/d3dim/{Makefile.in,d3dim.spec},
//! with libs/winecrt0/{crt_dllmain.c,dll_main.c,stub.c} as entry/stub references.
//!
//! All 13 exports are unknown-signature exception stubs in literal spec order. The
//! nonexported entry implements the default DllMain and only the verified no-op CRT
//! callback effects of the exact installed i386 image audited by the live oracle. It
//! does not implement general DllMainCRTStartup callback lists or infer their
//! contents from the d3dim source inventory. No logger, allocator, TLS, module C,
//! forwarder, data export, builtin marker, or prefer-native flag is used.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(target_arch = "x86")))]
compile_error!("mpf-d3dim-runtime supports i686-pc-windows-gnu only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 10] = *b"d3dim.dll\0";

    // Naked entries avoid guessed argument cleanup and Rust abort landing pads
    // when caller SEH unwinds out of a noncontinuable Wine stub exception.
    macro_rules! stubs {
        ($($symbol:ident => $storage:ident = $name:literal),+ $(,)?) => {
            $(
                #[cfg(all(windows, not(test)))]
                static $storage: [u8; $name.len()] = *$name;

                /// Unknown-signature Wine stub; never returns or pops caller arguments.
                ///
                /// # Safety
                /// Enter through the native ABI; caller SEH may unwind out of this stub.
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
        mpf_D3DFree => FUNCTION_1 = b"D3DFree\0",
        mpf_D3DMalloc => FUNCTION_2 = b"D3DMalloc\0",
        mpf_D3DRealloc => FUNCTION_3 = b"D3DRealloc\0",
        mpf_Direct3DCreate => FUNCTION_4 = b"Direct3DCreate\0",
        mpf_Direct3DCreateDevice => FUNCTION_5 = b"Direct3DCreateDevice\0",
        mpf_Direct3DCreateTexture => FUNCTION_6 = b"Direct3DCreateTexture\0",
        mpf_Direct3DGetSWRastZPixFmts => FUNCTION_7 = b"Direct3DGetSWRastZPixFmts\0",
        mpf_Direct3D_HALCleanUp => FUNCTION_8 = b"Direct3D_HALCleanUp\0",
        mpf_FlushD3DDevices2 => FUNCTION_9 = b"FlushD3DDevices2\0",
        mpf_FlushD3DDevices => FUNCTION_10 = b"FlushD3DDevices\0",
        mpf_PaletteAssociateNotify => FUNCTION_11 = b"PaletteAssociateNotify\0",
        mpf_PaletteUpdateNotify => FUNCTION_12 = b"PaletteUpdateNotify\0",
        mpf_SurfaceFlipNotify => FUNCTION_13 = b"SurfaceFlipNotify\0",
    }

    #[cfg(test)]
    const EXPORTS: [&str; 13] = [
        "D3DFree",
        "D3DMalloc",
        "D3DRealloc",
        "Direct3DCreate",
        "Direct3DCreateDevice",
        "Direct3DCreateTexture",
        "Direct3DGetSWRastZPixFmts",
        "Direct3D_HALCleanUp",
        "FlushD3DDevices2",
        "FlushD3DDevices",
        "PaletteAssociateNotify",
        "PaletteUpdateNotify",
        "SurfaceFlipNotify",
    ];

    /// Nonexported entry for the default winecrt0 `DllMain` contract and the pinned
    /// image's verified no-op CRT registration effects. General CRT callback execution
    /// is deliberately outside this implementation's scope.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    /// Neither `reserved` nor any pointer passed on other reasons is accessed.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_d3dim_entry(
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
            // LLVM adds the leading COFF underscore to x86 static symbols.
            #[link_name = "_imp__DisableThreadLibraryCalls@4"]
            pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32;
            #[link_name = "_imp__RaiseException@16"]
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
        fn default_entry_attach_contract_ignores_backend_result_and_preserves_inputs() {
            let entry: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                mpf_d3dim_entry;
            assert_eq!(size_of::<i32>(), 4);
            let mut reserved = [0xa5u8; 32];
            for result in [0, 1, -1] {
                native::RESULT.with(|value| value.set(result));
                for module in [0usize, 1, 0x1234, usize::MAX] {
                    for pointer in [0, 1, usize::MAX, reserved.as_mut_ptr() as usize] {
                        for reason in [0, 1, 2, 3, 4, u32::MAX] {
                            native::CALLS.with(|calls| calls.borrow_mut().clear());
                            let observed =
                                unsafe { entry(module as *mut _, reason, pointer as *mut _) };
                            assert_eq!(observed, 1);
                            let expected = if reason == DLL_PROCESS_ATTACH {
                                vec![module]
                            } else {
                                vec![]
                            };
                            native::CALLS.with(|calls| assert_eq!(*calls.borrow(), expected));
                        }
                    }
                }
            }
            assert_eq!(reserved, [0xa5; 32]);
        }

        #[test]
        fn all_13_stub_payloads_have_exact_persistent_module_and_function_strings() {
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(&MODULE, b"d3dim.dll\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            assert_eq!(STUBS.len(), 13);
            assert_eq!(EXPORTS.len(), 13);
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
        fn definitions_preserve_spec_order_not_sorted_name_order() {
            let spec = include_str!("../tests/data/d3dim.spec");
            let spec_names: Vec<_> = spec
                .lines()
                .map(|line| line.strip_prefix("@ stub ").unwrap())
                .collect();
            assert_eq!(spec_names, EXPORTS);
            let mut sorted = EXPORTS;
            sorted.sort_unstable();
            assert_ne!(EXPORTS, sorted);
            assert_eq!(sorted[8], "FlushD3DDevices");
            assert_eq!(sorted[9], "FlushD3DDevices2");
            assert_eq!(EXPORTS[8], "FlushD3DDevices2");
            assert_eq!(EXPORTS[9], "FlushD3DDevices");

            let definition = include_str!("../d3dim-i686.def");
            let mut lines = definition.lines();
            assert_eq!(lines.next(), Some("LIBRARY d3dim.dll"));
            assert_eq!(lines.next(), Some("EXPORTS"));
            let rows: Vec<_> = lines.map(str::trim).collect();
            assert_eq!(rows.len(), 13);
            for (index, (row, expected)) in rows.iter().zip(EXPORTS).enumerate() {
                assert_eq!(*row, format!("{expected}=mpf_{expected} @{}", index + 1));
            }
            assert_eq!(rows[8], "FlushD3DDevices2=mpf_FlushD3DDevices2 @9");
            assert_eq!(rows[9], "FlushD3DDevices=mpf_FlushD3DDevices @10");
            for forbidden in [
                "DllMain",
                "mpf_d3dim_entry",
                "PRIVATE",
                "DATA",
                "NONAME",
                "FORWARD",
            ] {
                assert!(!definition.contains(forbidden));
            }
        }
    }
}

#[cfg(windows)]
pub use runtime::*;

#[cfg(all(windows, not(test), target_arch = "x86"))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}
