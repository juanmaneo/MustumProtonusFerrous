//! Native Windows x86/x64 port of Wine tag `wine-11.22` (commit 9f8c4ae):
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/msvcp140_codecvt_ids/main.c>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/msvcp140_codecvt_ids/msvcp140_codecvt_ids.spec>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/msvcp140_codecvt_ids/Makefile.in>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/libs/winecrt0/dll_main.c>.
//! The DLL exports four writable, zero-initialized `locale_id { size_t id; }`
//! objects as data. Consumers (msvcp140 locale code) assign the ids; this module
//! never reads or writes them. The default winecrt0 DllMain is the nonexported
//! entry point. There is no allocator, TLS, CRT startup, or portable-model dependency.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-msvcp140_codecvt_ids-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_upper_case_globals)] // Exported symbol names mirror Wine's C globals.
mod runtime {
    use core::cell::UnsafeCell;
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;

    /// Wine's `locale_id`: one pointer-sized, caller-writable `size_t`.
    #[repr(transparent)]
    pub struct LocaleId(UnsafeCell<usize>);

    // The DLL itself never accesses the storage; synchronization is the
    // responsibility of the importing C++ runtime, exactly as in Wine.
    unsafe impl Sync for LocaleId {}

    impl LocaleId {
        const fn zero() -> Self {
            Self(UnsafeCell::new(0))
        }

        pub fn get(&self) -> *mut usize {
            self.0.get()
        }
    }

    /// `?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A`, ordinal 1.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub static mpf_codecvt_char16_id: LocaleId = LocaleId::zero();
    /// `?id@?$codecvt@_S_QU_Mbstatet@@@std@@2V0locale@2@A`, ordinal 2.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub static mpf_codecvt_char16_char8_id: LocaleId = LocaleId::zero();
    /// `?id@?$codecvt@_UDU_Mbstatet@@@std@@2V0locale@2@A`, ordinal 3.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub static mpf_codecvt_char32_id: LocaleId = LocaleId::zero();
    /// `?id@?$codecvt@_U_QU_Mbstatet@@@std@@2V0locale@2@A`, ordinal 4.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub static mpf_codecvt_char32_char8_id: LocaleId = LocaleId::zero();

    /// Nonexported loader entry, implementing the default winecrt0 DllMain.
    ///
    /// # Safety
    /// On process attach, `module` must be a module handle accepted by
    /// DisableThreadLibraryCalls. Other arguments are ignored.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_msvcp140_codecvt_ids_entry(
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

        const NAMES: [(&str, &str); 4] = [
            (
                "?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A",
                "mpf_codecvt_char16_id",
            ),
            (
                "?id@?$codecvt@_S_QU_Mbstatet@@@std@@2V0locale@2@A",
                "mpf_codecvt_char16_char8_id",
            ),
            (
                "?id@?$codecvt@_UDU_Mbstatet@@@std@@2V0locale@2@A",
                "mpf_codecvt_char32_id",
            ),
            (
                "?id@?$codecvt@_U_QU_Mbstatet@@@std@@2V0locale@2@A",
                "mpf_codecvt_char32_char8_id",
            ),
        ];

        #[test]
        fn objects_are_distinct_pointer_sized_zeroed_and_writable() {
            assert_eq!(
                core::mem::size_of::<LocaleId>(),
                core::mem::size_of::<usize>()
            );
            assert_eq!(
                core::mem::align_of::<LocaleId>(),
                core::mem::align_of::<usize>()
            );
            let ids = [
                &mpf_codecvt_char16_id,
                &mpf_codecvt_char16_char8_id,
                &mpf_codecvt_char32_id,
                &mpf_codecvt_char32_char8_id,
            ];
            let addresses: Vec<usize> = ids.iter().map(|id| id.get() as usize).collect();
            for (i, a) in addresses.iter().enumerate() {
                assert_eq!(a % core::mem::align_of::<usize>(), 0);
                assert!(addresses[i + 1..].iter().all(|b| b != a));
            }
            for id in ids {
                assert_eq!(unsafe { id.get().read_volatile() }, 0);
            }
            for (i, id) in ids.iter().enumerate() {
                unsafe { id.get().write_volatile(0x1000 + i) };
            }
            for (i, id) in ids.iter().enumerate() {
                assert_eq!(unsafe { id.get().read_volatile() }, 0x1000 + i);
                unsafe { id.get().write_volatile(0) };
            }
        }

        #[test]
        fn entry_disables_thread_notifications_only_on_process_attach() {
            let module = 0x1234usize as *mut c_void;
            for result in [0, 1] {
                native::RESULT.with(|value| value.set(result));
                native::CALLS.with(|calls| calls.borrow_mut().clear());
                for reason in [0, 1, 2, 3, 4, u32::MAX] {
                    assert_eq!(
                        unsafe {
                            mpf_msvcp140_codecvt_ids_entry(
                                module,
                                reason,
                                usize::MAX as *mut c_void,
                            )
                        },
                        1
                    );
                }
                native::CALLS.with(|calls| assert_eq!(*calls.borrow(), [module as usize]));
            }
        }

        #[test]
        fn definition_exports_exactly_the_four_spec_data_objects() {
            let rows: Vec<_> = include_str!("../msvcp140_codecvt_ids.def")
                .lines()
                .map(str::trim)
                .collect();
            let mut expected = vec![
                "LIBRARY msvcp140_codecvt_ids.dll".to_owned(),
                "EXPORTS".to_owned(),
            ];
            for (ordinal, (public, symbol)) in NAMES.iter().enumerate() {
                expected.push(format!("\"{public}\"={symbol} @{} DATA", ordinal + 1));
            }
            assert_eq!(rows, expected);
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
