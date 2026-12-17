//! Native Windows x86/x64 port of Wine tag `wine-11.22` (commit 9f8c4ae):
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/bcryptprimitives/main.c>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/bcryptprimitives/bcryptprimitives.spec>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/bcryptprimitives/Makefile.in>,
//! <https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/libs/winecrt0/dll_main.c>.
//! `ProcessPrng` fills the buffer through advapi32's `SystemFunction036`
//! (`RtlGenRandom`) in chunks of at most `ULONG_MAX` bytes. The default winecrt0
//! DllMain is the nonexported entry. There is no allocator, TLS or CRT startup.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-bcryptprimitives-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case, non_upper_case_globals)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;

    /// Wine's `BOOL WINAPI ProcessPrng(BYTE *data, SIZE_T size)`.
    ///
    /// # Safety
    /// `data` is passed unchanged (advanced per chunk) to `RtlGenRandom`; the
    /// caller owns its validity, exactly as in Wine. Faults raised by the
    /// backend propagate to the caller.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_ProcessPrng(data: *mut u8, size: usize) -> i32 {
        let mut data = data;
        let mut size = size;
        while size != 0 {
            let len = if size > u32::MAX as usize {
                u32::MAX as usize
            } else {
                size
            };
            // RtlGenRandom returns BOOLEAN: only the low byte is meaningful.
            if unsafe { (native::SystemFunction036)(data.cast(), len as u32) } == 0 {
                return 0; // "This should be unreachable"
            }
            data = data.wrapping_add(len);
            size -= len;
        }
        1
    }

    /// Nonexported loader entry, implementing the default winecrt0 DllMain.
    ///
    /// # Safety
    /// On process attach, `module` must be a module handle accepted by
    /// DisableThreadLibraryCalls. Other arguments are ignored.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_bcryptprimitives_entry(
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
    mod native {
        use core::ffi::c_void;

        unsafe extern "system" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_DisableThreadLibraryCalls")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__DisableThreadLibraryCalls@4")]
            pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32;
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_SystemFunction036")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__SystemFunction036@8")]
            pub static SystemFunction036: unsafe extern "system" fn(*mut c_void, u32) -> u8;
        }
    }

    #[cfg(test)]
    mod native {
        use core::cell::{Cell, RefCell};
        use core::ffi::c_void;

        std::thread_local! {
            pub static CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
            pub static RESULT: Cell<i32> = const { Cell::new(0) };
            pub static RANDOM: RefCell<Vec<(usize, u32)>> = const { RefCell::new(Vec::new()) };
            pub static RANDOM_RESULTS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            CALLS.with(|calls| calls.borrow_mut().push(module as usize));
            RESULT.with(Cell::get)
        }

        unsafe extern "system" fn random(data: *mut c_void, len: u32) -> u8 {
            RANDOM.with(|calls| calls.borrow_mut().push((data as usize, len)));
            RANDOM_RESULTS.with(|results| {
                let mut results = results.borrow_mut();
                if results.is_empty() {
                    1
                } else {
                    results.remove(0)
                }
            })
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;
        pub static SystemFunction036: unsafe extern "system" fn(*mut c_void, u32) -> u8 = random;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn run(data: usize, size: usize, results: &[u8]) -> (i32, Vec<(usize, u32)>) {
            native::RANDOM.with(|calls| calls.borrow_mut().clear());
            native::RANDOM_RESULTS.with(|r| *r.borrow_mut() = results.to_vec());
            let result = unsafe { mpf_ProcessPrng(data as *mut u8, size) };
            (result, native::RANDOM.with(|calls| calls.borrow().clone()))
        }

        #[test]
        fn zero_size_returns_true_without_backend_call() {
            for data in [0, 1, 0x1000, usize::MAX] {
                assert_eq!(run(data, 0, &[]), (1, vec![]));
            }
        }

        #[test]
        fn single_chunk_passes_pointer_and_length_unchanged() {
            for size in [1usize, 2, 16, 4096, u32::MAX as usize] {
                assert_eq!(run(0x1000, size, &[]), (1, vec![(0x1000, size as u32)]));
            }
            assert_eq!(run(0, 16, &[]), (1, vec![(0, 16)]));
        }

        #[test]
        fn boolean_failure_stops_immediately() {
            assert_eq!(run(0x1000, 16, &[0]), (0, vec![(0x1000, 16)]));
            assert_eq!(run(0x1000, 16, &[2]), (1, vec![(0x1000, 16)]));
        }

        #[cfg(target_pointer_width = "64")]
        #[test]
        fn large_sizes_are_split_at_ulong_max() {
            let max = u32::MAX as usize;
            assert_eq!(
                run(0x1000, max + 6, &[]),
                (1, vec![(0x1000, u32::MAX), (0x1000 + max, 6)])
            );
            assert_eq!(
                run(0x1000, 2 * max, &[]),
                (1, vec![(0x1000, u32::MAX), (0x1000 + max, u32::MAX)])
            );
            assert_eq!(
                run(0x1000, max + 1, &[1, 0]),
                (0, vec![(0x1000, u32::MAX), (0x1000 + max, 1)])
            );
            assert_eq!(run(0x1000, max + 1, &[0]), (0, vec![(0x1000, u32::MAX)]));
            // Pointer arithmetic wraps like Wine's byte pointer would on overflow.
            assert_eq!(
                run(usize::MAX - 1, max + 1, &[]),
                (1, vec![(usize::MAX - 1, u32::MAX), (max - 2, 1)])
            );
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
                            mpf_bcryptprimitives_entry(module, reason, usize::MAX as *mut c_void)
                        },
                        1
                    );
                }
                native::CALLS.with(|calls| assert_eq!(*calls.borrow(), [module as usize]));
            }
        }

        #[test]
        fn definitions_export_only_process_prng_with_correct_stack_size() {
            for (definition, symbol) in [
                (include_str!("../bcryptprimitives.def"), "mpf_ProcessPrng"),
                (
                    include_str!("../bcryptprimitives-i686.def"),
                    "mpf_ProcessPrng@8",
                ),
            ] {
                let rows: Vec<_> = definition.lines().map(str::trim).collect();
                assert_eq!(
                    rows,
                    [
                        "LIBRARY bcryptprimitives.dll".to_owned(),
                        "EXPORTS".to_owned(),
                        format!("ProcessPrng={symbol} @1"),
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
