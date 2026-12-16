//! Native x86/x64 Windows ABI port of Wine 11.22 gameinput.dll at
//! commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//! Wine debug logging uses ntdll's dynamically resolved Wine helpers when available.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-gameinput-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    #[cfg(any(not(windows), test))]
    pub extern "system" fn mpf_GameInputCreate(out: *mut c_void) -> i32 {
        let _ = out;
        0x80004001u32 as i32 // E_NOTIMPL
    }

    #[cfg_attr(windows, unsafe(no_mangle))]
    pub extern "system" fn mpf_DllCanUnloadNow() -> i32 {
        1 // S_FALSE
    }

    #[cfg(any(not(windows), test))]
    pub extern "system" fn mpf_DllGetClassObject(
        clsid: *const c_void,
        riid: *const c_void,
        out: *mut c_void,
    ) -> i32 {
        let _ = (clsid, riid, out);
        0x80040111u32 as i32
    }

    #[cfg(all(windows, not(test)))]
    mod debug {
        include!("debug.rs");
    }

    /// Default winecrt0 DllMain, selected as the nonexported PE entry point.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by DisableThreadLibraryCalls.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_gameinput_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == 1 {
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
        fn signatures_and_raw_arguments() {
            let create: extern "system" fn(*mut c_void) -> i32 = mpf_GameInputCreate;
            let unload: extern "system" fn() -> i32 = mpf_DllCanUnloadNow;
            let class: extern "system" fn(*const c_void, *const c_void, *mut c_void) -> i32 =
                mpf_DllGetClassObject;
            let _: unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32 =
                mpf_gameinput_entry;
            let mut sentinel = 0x12345678u32;
            let writable = (&mut sentinel as *mut u32).cast::<c_void>();
            let ptrs = [
                core::ptr::null_mut(),
                core::ptr::dangling_mut::<c_void>(),
                writable,
                usize::MAX as *mut c_void,
            ];
            assert_eq!(unload(), 1);
            for &a in &ptrs {
                assert_eq!(create(a) as u32, 0x80004001);
                for &b in &ptrs {
                    for &out in &ptrs {
                        assert_eq!(class(a, b, out) as u32, 0x80040111);
                    }
                }
            }
            assert_eq!(sentinel, 0x12345678);
        }

        #[test]
        fn entry_disables_thread_calls_only_on_attach_and_ignores_failure() {
            let module = 0x1234usize as *mut c_void;
            for result in [0, 1] {
                native::RESULT.with(|value| value.set(result));
                native::CALLS.with(|calls| calls.borrow_mut().clear());
                for reason in [0, 1, 2, 3, 4, 0x7fff_ffff, 0x8000_0000, u32::MAX] {
                    for reserved in [core::ptr::null_mut(), usize::MAX as *mut c_void] {
                        assert_eq!(unsafe { mpf_gameinput_entry(module, reason, reserved) }, 1);
                    }
                }
                native::CALLS.with(|calls| assert_eq!(*calls.borrow(), [module as usize; 2]));
            }
        }

        #[test]
        fn definitions_expose_exact_ordinals_private_and_stdcall_sizes() {
            for (def, create, unload, class) in [
                (
                    include_str!("../gameinput.def"),
                    "mpf_GameInputCreate",
                    "mpf_DllCanUnloadNow",
                    "mpf_DllGetClassObject",
                ),
                (
                    include_str!("../gameinput-i686.def"),
                    "mpf_GameInputCreate@4",
                    "mpf_DllCanUnloadNow@0",
                    "mpf_DllGetClassObject@12",
                ),
            ] {
                let rows: Vec<_> = def.lines().map(str::trim).collect();
                assert_eq!(
                    rows,
                    [
                        "LIBRARY gameinput.dll".to_owned(),
                        "EXPORTS".to_owned(),
                        format!("GameInputCreate={create} @1"),
                        format!("DllCanUnloadNow={unload} @2 PRIVATE"),
                        format!("DllGetClassObject={class} @3 PRIVATE")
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
