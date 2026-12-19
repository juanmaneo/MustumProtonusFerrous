//! Native x86/x64 implementation of Wine 11.22 `initpki.dll`.
//!
//! The DLL-specific sources contain two unknown-signature Wine stubs and no
//! resource section. Wine's shared `winecrt0` defaults supply its entry and
//! `DllRegisterServer`/`DllUnregisterServer` wrappers. With no `WINE_REGISTRY`
//! resources to enumerate, both registration functions return `S_OK` after one
//! `EnumResourceNamesW` call. The Makefile's `--prefer-native` setting is
//! preserved in the PE characteristic by the builder.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-initpki-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 12] = *b"initpki.dll\0";
    static WINE_REGISTRY: [u16; 14] = [
        b'W' as u16,
        b'I' as u16,
        b'N' as u16,
        b'E' as u16,
        b'_' as u16,
        b'R' as u16,
        b'E' as u16,
        b'G' as u16,
        b'I' as u16,
        b'S' as u16,
        b'T' as u16,
        b'R' as u16,
        b'Y' as u16,
        0,
    ];

    type EnumResourceCallback =
        unsafe extern "system" fn(*mut c_void, *const u16, *mut u16, isize) -> i32;

    macro_rules! stubs {
        ($($symbol:ident => $storage:ident = $name:literal),+ $(,)?) => {
            $(
                #[cfg(all(windows, not(test)))]
                static $storage: [u8; $name.len()] = *$name;

                /// Unknown-signature Wine stub; it never returns or removes caller arguments.
                ///
                /// # Safety
                /// Enter only through the native ABI; caller-side exception handling may unwind it.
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

                /// Unknown-signature Wine stub; it never returns or removes caller arguments.
                ///
                /// # Safety
                /// Enter only through the native ABI; caller-side exception handling may unwind it.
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
        mpf_DllInstall => DLL_INSTALL = b"DllInstall\0",
        mpf_InitializePKI => INITIALIZE_PKI = b"InitializePKI\0",
    }

    /// Wine's default `BOOL WINAPI DllMain(HINSTANCE, DWORD, void *)`.
    ///
    /// # Safety
    /// On process attach, `module` must be accepted by `DisableThreadLibraryCalls`.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_initpki_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            unsafe { (native::DisableThreadLibraryCalls)(module) };
        }
        1
    }

    /// `DllRegisterServer` from `winecrt0/dll_register.c` for this source's
    /// resource-free image. Wine initializes `S_OK`, enumerates `WINE_REGISTRY`
    /// resources, then returns the result; the callback cannot run because this
    /// DLL has no resource directory.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_DllRegisterServer() -> i32 {
        unsafe { enumerate_registry_resources() };
        0
    }

    /// `DllUnregisterServer` from `winecrt0/dll_register.c` for this resource-free image.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_DllUnregisterServer() -> i32 {
        unsafe { enumerate_registry_resources() };
        0
    }

    unsafe fn enumerate_registry_resources() {
        let module = image_base();
        let _ = unsafe {
            (native::EnumResourceNamesW)(
                module,
                WINE_REGISTRY.as_ptr(),
                Some(no_resource_callback),
                0,
            )
        };
    }

    unsafe extern "system" fn no_resource_callback(
        _module: *mut c_void,
        _resource_type: *const u16,
        _name: *mut u16,
        _parameter: isize,
    ) -> i32 {
        0
    }

    #[cfg(all(windows, not(test)))]
    fn image_base() -> *mut c_void {
        // PE images are loaded at 64-KiB-aligned bases; this function is in this DLL.
        (mpf_initpki_entry as *const () as usize & !0xffff) as *mut c_void
    }

    #[cfg(test)]
    fn image_base() -> *mut c_void {
        0x1000_0000usize as *mut c_void
    }

    #[cfg(all(windows, not(test)))]
    #[allow(non_upper_case_globals)]
    mod native {
        use super::{c_void, EnumResourceCallback};

        unsafe extern "system" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_DisableThreadLibraryCalls")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__DisableThreadLibraryCalls@4")]
            pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32;
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_EnumResourceNamesW")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__EnumResourceNamesW@16")]
            pub static EnumResourceNamesW: unsafe extern "system" fn(
                *mut c_void,
                *const u16,
                Option<EnumResourceCallback>,
                isize,
            ) -> i32;
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_RaiseException")]
            #[cfg_attr(target_arch = "x86", link_name = "_imp__RaiseException@16")]
            pub static RaiseException:
                unsafe extern "system-unwind" fn(u32, u32, u32, *const usize);
        }
    }

    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    mod native {
        use super::{c_void, EnumResourceCallback};
        use core::cell::{Cell, RefCell};

        thread_local! {
            pub static DISABLE_CALLS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
            pub static ENUM_CALLS: RefCell<Vec<(usize, Vec<u16>, bool, isize)>> = const { RefCell::new(Vec::new()) };
            pub static DISABLE_RESULT: Cell<i32> = const { Cell::new(0) };
            pub static ENUM_RESULT: Cell<i32> = const { Cell::new(1) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            DISABLE_CALLS.with(|calls| calls.borrow_mut().push(module as usize));
            DISABLE_RESULT.with(Cell::get)
        }

        unsafe extern "system" fn enumerate(
            module: *mut c_void,
            resource_type: *const u16,
            callback: Option<EnumResourceCallback>,
            parameter: isize,
        ) -> i32 {
            let mut value = Vec::new();
            for index in 0..14 {
                let unit = unsafe { *resource_type.add(index) };
                value.push(unit);
                if unit == 0 {
                    break;
                }
            }
            ENUM_CALLS.with(|calls| {
                calls
                    .borrow_mut()
                    .push((module as usize, value, callback.is_some(), parameter));
            });
            ENUM_RESULT.with(Cell::get)
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;
        pub static EnumResourceNamesW: unsafe extern "system" fn(
            *mut c_void,
            *const u16,
            Option<EnumResourceCallback>,
            isize,
        ) -> i32 = enumerate;
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use core::ffi::CStr;

        const EXPECTED_STUBS: [&str; 2] = ["DllInstall", "InitializePKI"];

        #[test]
        fn stub_names_match_the_pinned_spec_and_module_payload() {
            let spec: Vec<_> = include_str!("../tests/data/initpki.spec")
                .lines()
                .filter_map(|line| line.strip_prefix("@ stub "))
                .collect();
            assert_eq!(spec, EXPECTED_STUBS);
            assert_eq!(MODULE, *b"initpki.dll\0");
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(STUBS.len(), EXPECTED_STUBS.len());
            for (index, (symbol, name)) in STUBS.iter().enumerate() {
                assert_eq!(*symbol, format!("mpf_{}", EXPECTED_STUBS[index]));
                assert_eq!(
                    CStr::from_bytes_with_nul(name).unwrap().to_bytes(),
                    EXPECTED_STUBS[index].as_bytes()
                );
            }
        }

        #[test]
        fn registration_exports_enumerate_resource_type_and_return_success() {
            let expected_type = [
                b'W' as u16,
                b'I' as u16,
                b'N' as u16,
                b'E' as u16,
                b'_' as u16,
                b'R' as u16,
                b'E' as u16,
                b'G' as u16,
                b'I' as u16,
                b'S' as u16,
                b'T' as u16,
                b'R' as u16,
                b'Y' as u16,
                0,
            ];
            for result in [0, 1, -1] {
                native::ENUM_RESULT.with(|value| value.set(result));
                native::ENUM_CALLS.with(|calls| calls.borrow_mut().clear());
                assert_eq!(unsafe { mpf_DllRegisterServer() }, 0);
                assert_eq!(unsafe { mpf_DllUnregisterServer() }, 0);
                native::ENUM_CALLS.with(|calls| {
                    assert_eq!(
                        calls.borrow().as_slice(),
                        &[
                            (0x1000_0000, expected_type.to_vec(), true, 0),
                            (0x1000_0000, expected_type.to_vec(), true, 0),
                        ]
                    );
                });
            }
        }

        #[test]
        fn default_entry_only_disables_thread_notifications_on_attach() {
            for result in [0, 1, -1] {
                native::DISABLE_RESULT.with(|value| value.set(result));
                for reason in [0, 1, 2, 3, 4, u32::MAX] {
                    native::DISABLE_CALLS.with(|calls| calls.borrow_mut().clear());
                    let module = 0x1234usize as *mut c_void;
                    assert_eq!(
                        unsafe { mpf_initpki_entry(module, reason, usize::MAX as *mut c_void) },
                        1
                    );
                    native::DISABLE_CALLS.with(|calls| {
                        let expected: &[usize] = if reason == DLL_PROCESS_ATTACH {
                            &[0x1234]
                        } else {
                            &[]
                        };
                        assert_eq!(calls.borrow().as_slice(), expected);
                    });
                }
            }
        }
    }
}

#[cfg(windows)]
pub use runtime::*;

#[cfg(all(windows, not(test)))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}
