//! Native x86/x64 implementation of Wine 11.22 `dlls/wmilib.sys/{main.c,wmilib.sys.spec}`
//! and the exception contract of `libs/winecrt0/stub.c`.
//!
//! The nonexported driver entry returns STATUS_SUCCESS without touching its two
//! pointers. There is no DllMain, logger, allocator, TLS or CRT initialization.
//! Unknown-signature exports raise noncontinuable Wine stub exceptions; they
//! never return or clean up guessed caller arguments. `xtask wmilib-sys` links
//! this archive with kernel32 and deliberately uses sub-page PE alignment so
//! Wine classifies the unmarked native-subsystem image as a driver.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-wmilib-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 11] = *b"wmilib.sys\0";

    // Foreign exceptions must not unwind through Rust-generated abort landing
    // pads. Naked entries also avoid inventing signatures for Wine spec stubs.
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
                        // Wine skips base relocations for sub-page images. The
                        // call's return PC anchors all three signed COFF REL32
                        // offsets; there are no absolute image addresses here.
                        // Only volatile eax/ecx/edx are changed, not caller SEH
                        // state or any nonvolatile general-purpose register.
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
                        // Keep both string pointers and the IAT slot address
                        // stable across retries, but reread the slot each time.
                        "mov edx, [esp + 8]",
                        "mov eax, esp",
                        "push eax",
                        "push {count}",
                        "push {flags}",
                        "push {code}",
                        // stdcall RaiseException cleans up these four arguments.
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
        mpf_DllInitialize => INITIALIZE = b"DllInitialize\0",
        mpf_DllUnload => UNLOAD = b"DllUnload\0",
        mpf_WmiCompleteRequest => COMPLETE = b"WmiCompleteRequest\0",
        mpf_WmiFireEvent => FIRE = b"WmiFireEvent\0",
        mpf_WmiSystemControl => CONTROL = b"WmiSystemControl\0",
    }

    /// Nonexported `NTSTATUS WINAPI DriverEntry(DRIVER_OBJECT *, UNICODE_STRING *)`.
    /// Neither pointer is accessed, even when null or invalid. On x86 this is @8.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub extern "system" fn mpf_wmilib_entry(_driver: *mut c_void, _path: *mut c_void) -> i32 {
        0
    }

    #[cfg(all(windows, not(test)))]
    #[allow(non_upper_case_globals)]
    mod native {
        unsafe extern "system" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_RaiseException")]
            // LLVM adds the leading COFF underscore to x86 static symbols.
            #[cfg_attr(target_arch = "x86", link_name = "_imp__RaiseException@16")]
            pub static RaiseException:
                unsafe extern "system-unwind" fn(u32, u32, u32, *const usize);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use core::ffi::CStr;
        use core::mem::{align_of, size_of};

        #[test]
        fn entry_has_two_pointer_system_abi_and_returns_success_without_accesses() {
            let entry: extern "system" fn(*mut c_void, *mut c_void) -> i32 = mpf_wmilib_entry;
            assert_eq!(size_of::<i32>(), 4);
            let mut driver = [0xa5u8; 64];
            let mut path = [0x5au8; 32];
            for d in [0, 1, usize::MAX, driver.as_mut_ptr() as usize] {
                for p in [0, 1, usize::MAX, path.as_mut_ptr() as usize] {
                    assert_eq!(entry(d as *mut c_void, p as *mut c_void), 0);
                }
            }
            assert_eq!(driver, [0xa5; 64]);
            assert_eq!(path, [0x5a; 32]);
        }

        #[test]
        fn stub_exception_metadata_and_persistent_strings_match_wine() {
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(&MODULE, b"wmilib.sys\0");
            assert_eq!(size_of::<[usize; 2]>(), 2 * size_of::<*const u8>());
            assert_eq!(align_of::<[usize; 2]>(), align_of::<usize>());
            let expected = [
                "DllInitialize",
                "DllUnload",
                "WmiCompleteRequest",
                "WmiFireEvent",
                "WmiSystemControl",
            ];
            assert_eq!(STUBS.len(), 5);
            for ((symbol, bytes), expected) in STUBS.iter().zip(expected) {
                let function = CStr::from_bytes_with_nul(bytes).unwrap();
                assert_eq!(*symbol, format!("mpf_{expected}"));
                assert_eq!(function.to_bytes(), expected.as_bytes());
                let args = [MODULE.as_ptr() as usize, function.as_ptr() as usize];
                assert_eq!(
                    unsafe { CStr::from_ptr(args[0] as *const _) }.to_bytes_with_nul(),
                    &MODULE
                );
                assert_eq!(unsafe { CStr::from_ptr(args[1] as *const _) }, function);
            }
        }

        #[test]
        fn definitions_export_only_the_five_private_unknown_signature_stubs() {
            for definition in [
                include_str!("../wmilib.def"),
                include_str!("../wmilib-i686.def"),
            ] {
                let mut lines = definition.lines();
                assert_eq!(lines.next(), Some("LIBRARY wmilib.sys"));
                assert_eq!(lines.next(), Some("EXPORTS"));
                let rows: Vec<_> = lines.map(str::trim).collect();
                assert_eq!(rows.len(), 5);
                for (index, (row, (_, bytes))) in rows.iter().zip(STUBS).enumerate() {
                    let name = CStr::from_bytes_with_nul(bytes).unwrap().to_str().unwrap();
                    assert_eq!(*row, format!("{name}=mpf_{name} @{} PRIVATE", index + 1));
                }
                assert!(!definition.contains("DllMain"));
                assert!(!definition.contains("mpf_wmilib_entry"));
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
