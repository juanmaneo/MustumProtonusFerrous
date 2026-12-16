//! Native Windows x86/x64 port of Wine tag `wine-11.22` (commit 9f8c4ae):
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/dmusic32/dmusic32.spec>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/dmusic32/dmusic32_main.c>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/dmusic32/Makefile.in>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/libs/winecrt0/dll_main.c>.
//! The two undocumented exports ignore their arguments and return S_OK; Wine's
//! FIXME diagnostics are omitted. The default DllMain is not a public export.
//! There is no allocator, TLS, CRT startup, or dependency on the portable model.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-dmusic32-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;

    /// Wine's HRESULT WINAPI (LPVOID, LPVOID, LPVOID); no pointer is read.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub extern "system" fn mpf_CreateCDirectMusicEmulatePort(
        _first: *mut c_void,
        _second: *mut c_void,
        _third: *mut c_void,
    ) -> i32 {
        0 // S_OK
    }

    /// Wine's HRESULT WINAPI (LPVOID, LPVOID); no pointer is read.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub extern "system" fn mpf_EnumLegacyDevices(_first: *mut c_void, _second: *mut c_void) -> i32 {
        0 // S_OK
    }

    /// Nonexported loader entry, implementing the default winecrt0 DllMain.
    ///
    /// # Safety
    /// On process attach, `module` must be a module handle accepted by
    /// DisableThreadLibraryCalls. Other arguments are ignored.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_dmusic32_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            // Wine ignores failure and always returns TRUE.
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

        #[test]
        fn signatures_and_ignored_pointer_values() {
            let create: extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 =
                mpf_CreateCDirectMusicEmulatePort;
            let enumerate: extern "system" fn(*mut c_void, *mut c_void) -> i32 =
                mpf_EnumLegacyDevices;
            let _: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                mpf_dmusic32_entry;
            assert_eq!(core::mem::size_of::<i32>(), 4);
            let mut sentinel = 0x12345678u32;
            let writable = (&mut sentinel as *mut u32).cast::<c_void>();
            for first in [
                core::ptr::null_mut(),
                core::ptr::dangling_mut::<c_void>(),
                writable,
                usize::MAX as *mut c_void,
            ] {
                for second in [core::ptr::null_mut(), writable, usize::MAX as *mut c_void] {
                    assert_eq!(enumerate(first, second), 0);
                    for third in [
                        core::ptr::null_mut(),
                        writable,
                        core::ptr::dangling_mut::<c_void>(),
                    ] {
                        assert_eq!(create(first, second, third), 0);
                    }
                }
            }
            assert_eq!(sentinel, 0x12345678);
        }

        #[test]
        fn entry_disables_thread_notifications_only_on_process_attach() {
            let module = 0x1234usize as *mut c_void;
            for result in [0, 1] {
                native::RESULT.with(|value| value.set(result));
                native::CALLS.with(|calls| calls.borrow_mut().clear());
                for reason in [0, 1, 2, 3, 4, u32::MAX] {
                    assert_eq!(
                        unsafe { mpf_dmusic32_entry(module, reason, usize::MAX as *mut c_void) },
                        1
                    );
                }
                native::CALLS.with(|calls| assert_eq!(*calls.borrow(), [module as usize]));
            }
        }

        #[test]
        fn definitions_have_only_the_two_named_exports_and_correct_stack_sizes() {
            for (definition, create, enumerate) in [
                (
                    include_str!("../dmusic32.def"),
                    "mpf_CreateCDirectMusicEmulatePort",
                    "mpf_EnumLegacyDevices",
                ),
                (
                    include_str!("../dmusic32-i686.def"),
                    "mpf_CreateCDirectMusicEmulatePort@12",
                    "mpf_EnumLegacyDevices@8",
                ),
            ] {
                let rows: Vec<_> = definition.lines().map(str::trim).collect();
                assert_eq!(
                    rows,
                    [
                        "LIBRARY dmusic32.dll".to_owned(),
                        "EXPORTS".to_owned(),
                        format!("CreateCDirectMusicEmulatePort={create} @1"),
                        format!("EnumLegacyDevices={enumerate} @2"),
                    ]
                );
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
