//! Native i686 implementation of Wine 11.22 `d3dim700.dll`'s 18 `@ stub`
//! exports and default DLL entry contract, pinned at
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! The stubs raise Wine's noncontinuable `EXCEPTION_WINE_STUB` with the exact
//! module and export strings. They do not invent signatures or return values.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(target_arch = "x86")))]
compile_error!("mpf-d3dim700-runtime supports i686-pc-windows-gnu only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 13] = *b"d3dim700.dll\0";

    macro_rules! stubs {
        ($($symbol:ident => $storage:ident = $name:literal),+ $(,)?) => {
            $(
                #[cfg(all(windows, not(test)))]
                static $storage: [u8; $name.len()] = *$name;

                /// Unknown-signature Wine stub; it never returns or cleans caller arguments.
                ///
                /// # Safety
                /// Enter through the native ABI; caller-side exception handling may unwind it.
                #[cfg(all(windows, not(test), target_arch = "x86"))]
                #[unsafe(no_mangle)]
                #[unsafe(naked)]
                pub unsafe extern "C" fn $symbol() -> ! {
                    core::arch::naked_asm!(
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
                        "mov edx, [esp + 8]",
                        "mov eax, esp",
                        "push eax",
                        "push {count}",
                        "push {flags}",
                        "push {code}",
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
            const STUBS: &[(&str, &[u8])] = &[$((stringify!($symbol), $name)),+];
        };
    }

    stubs! {
        mpf_D3DFree => FUNCTION_1 = b"D3DFree\0",
        mpf_D3DMalloc => FUNCTION_2 = b"D3DMalloc\0",
        mpf_D3DRealloc => FUNCTION_3 = b"D3DRealloc\0",
        mpf_Direct3DCreateDevice => FUNCTION_4 = b"Direct3DCreateDevice\0",
        mpf_CreateTexture => FUNCTION_5 = b"CreateTexture\0",
        mpf_D3DBreakVBLock => FUNCTION_6 = b"D3DBreakVBLock\0",
        mpf_D3DTextureUpdate => FUNCTION_7 = b"D3DTextureUpdate\0",
        mpf_DestroyTexture => FUNCTION_8 = b"DestroyTexture\0",
        mpf_Direct3DCreate => FUNCTION_9 = b"Direct3DCreate\0",
        mpf_Direct3D_HALCleanUp => FUNCTION_10 = b"Direct3D_HALCleanUp\0",
        mpf_FlushD3DDevices => FUNCTION_11 = b"FlushD3DDevices\0",
        mpf_GetLOD => FUNCTION_12 = b"GetLOD\0",
        mpf_GetPriority => FUNCTION_13 = b"GetPriority\0",
        mpf_PaletteAssociateNotify => FUNCTION_14 = b"PaletteAssociateNotify\0",
        mpf_PaletteUpdateNotify => FUNCTION_15 = b"PaletteUpdateNotify\0",
        mpf_SetLOD => FUNCTION_16 = b"SetLOD\0",
        mpf_SetPriority => FUNCTION_17 = b"SetPriority\0",
        mpf_SurfaceFlipNotify => FUNCTION_18 = b"SurfaceFlipNotify\0",
    }

    #[cfg(test)]
    const EXPORTS: [&str; 18] = [
        "D3DFree",
        "D3DMalloc",
        "D3DRealloc",
        "Direct3DCreateDevice",
        "CreateTexture",
        "D3DBreakVBLock",
        "D3DTextureUpdate",
        "DestroyTexture",
        "Direct3DCreate",
        "Direct3D_HALCleanUp",
        "FlushD3DDevices",
        "GetLOD",
        "GetPriority",
        "PaletteAssociateNotify",
        "PaletteUpdateNotify",
        "SetLOD",
        "SetPriority",
        "SurfaceFlipNotify",
    ];

    /// Default Wine CRT entry behavior: disable thread notifications on attach and
    /// return TRUE for all reasons. The CRT's no-op registration effects are not
    /// generalized beyond the installed Wine 11.22 image used by the oracle.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_d3dim700_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            unsafe { (native::DisableThreadLibraryCalls)(module) };
        }
        1
    }

    #[cfg(all(windows, not(test)))]
    #[allow(non_upper_case_globals)]
    mod native {
        use core::ffi::c_void;

        unsafe extern "system" {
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
        use core::cell::RefCell;
        use core::ffi::c_void;

        std::thread_local! {
            pub static CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            CALLS.with(|calls| calls.borrow_mut().push(module as usize));
            0
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use core::ffi::CStr;

        #[test]
        fn source_spec_and_definition_have_the_exact_18_export_order() {
            let spec: Vec<_> = include_str!("../tests/data/d3dim700.spec")
                .lines()
                .map(|line| line.strip_prefix("@ stub ").unwrap())
                .collect();
            assert_eq!(spec, EXPORTS);
            assert_eq!(STUBS.len(), EXPORTS.len());
            let definition = include_str!("../d3dim700-i686.def");
            let rows: Vec<_> = definition.lines().skip(2).collect();
            assert_eq!(rows.len(), EXPORTS.len());
            for (index, (row, expected)) in rows.iter().zip(EXPORTS).enumerate() {
                assert_eq!(
                    row.trim(),
                    format!("{expected}=mpf_{expected} @{}", index + 1)
                );
                let (symbol, bytes) = STUBS[index];
                assert_eq!(symbol, format!("mpf_{expected}"));
                assert_eq!(
                    CStr::from_bytes_with_nul(bytes).unwrap().to_bytes(),
                    expected.as_bytes()
                );
            }
        }

        #[test]
        fn each_stub_uses_wine_exception_record_and_persistent_payload_strings() {
            assert_eq!(MODULE, *b"d3dim700.dll\0");
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            for (name, bytes) in STUBS {
                let function = CStr::from_bytes_with_nul(bytes).unwrap();
                assert_eq!(
                    function.to_bytes(),
                    name.strip_prefix("mpf_").unwrap().as_bytes()
                );
                let payload = [MODULE.as_ptr(), function.as_ptr().cast::<u8>()];
                for _ in 0..2 {
                    assert_eq!(
                        unsafe { CStr::from_ptr(payload[0].cast()) }.to_bytes(),
                        b"d3dim700.dll"
                    );
                    assert_eq!(unsafe { CStr::from_ptr(payload[1].cast()) }, function);
                }
            }
        }

        #[test]
        fn default_entry_only_disables_thread_notifications_on_attach() {
            native::CALLS.with(|calls| calls.borrow_mut().clear());
            for reason in [0, 1, 2, 3, 4, u32::MAX] {
                let module = 0x1234usize as *mut c_void;
                assert_eq!(
                    unsafe { mpf_d3dim700_entry(module, reason, core::ptr::null_mut()) },
                    1
                );
                native::CALLS.with(|calls| {
                    let expected: &[usize] = if reason == DLL_PROCESS_ATTACH {
                        &[0x1234]
                    } else {
                        &[]
                    };
                    assert_eq!(calls.borrow().as_slice(), expected);
                    calls.borrow_mut().clear();
                });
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
