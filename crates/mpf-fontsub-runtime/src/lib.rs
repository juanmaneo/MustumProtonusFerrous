//! Native port of Wine 11.22 `dlls/fontsub/{main.c,fontsub.spec}` and
//! `include/fontsub.h`, pinned to 9f8c4ae4d35c7ff4153267aba9618c026f5f5583.
//! The `FIXME` diagnostic is omitted. Loader/stub behavior follows
//! `libs/winecrt0/{dll_main,stub}.c` at the same revision.
//!
//! Link the Windows staticlib with `fontsub[-i686].def`, kernel32 and ucrtbase,
//! without CRT startup or automatic exports. The nonexported loader entry is
//! `mpf_fontsub_entry` (x64), `_mpf_fontsub_entry@12` (x86).
//! `CreateFontPackage` and its allocator callbacks are cdecl, not stdcall.
//! Its production implementation is entirely naked assembly: native exceptions
//! from the allocator or memcpy can unwind to the caller without crossing a
//! Rust-generated abort boundary, including in panic=abort builds. Its Rust
//! declaration uses C-unwind; x64 has explicit handler-free unwind metadata.
//! The ordinary Rust body is only a host-test model, not the native call path.
//! `MergeFontPackage` has no known signature: its naked entry reads/pops no
//! caller arguments and raises the native noncontinuable Wine stub exception.
//!
//! No allocator, TLS, Rust initialization or MPF model dependency is required.
//! Non-Windows builds are inert except for unit tests.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-fontsub-runtime supports Windows x86 and x86_64 only");

#[cfg(any(windows, test))]
#[allow(non_snake_case)]
mod runtime {
    use core::ffi::c_void;

    const DLL_PROCESS_ATTACH: u32 = 1;
    const TTFCFP_SUBSET: u16 = 0;
    const ERR_GENERIC: u32 = 1000;
    const ERR_MEM: u32 = 1005;
    const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
    const EXCEPTION_NONCONTINUABLE: u32 = 1;
    const EXCEPTION_ARGUMENT_COUNT: u32 = 2;
    static MODULE: [u8; 12] = *b"fontsub.dll\0";
    static MERGE: [u8; 17] = *b"MergeFontPackage\0";

    /// Native 17-argument ULONG __cdecl CreateFontPackage, with foreign unwind.
    ///
    /// # Safety
    /// For format zero, the allocator, copy buffers and output pointers must
    /// satisfy the native C contract. Native exceptions may unwind to a caller
    /// handler; no Rust code, cleanup or exception personality is involved.
    #[cfg(all(windows, not(test)))]
    #[unsafe(no_mangle)]
    #[unsafe(naked)]
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C-unwind" fn mpf_CreateFontPackage(
        _src: *const u8,
        _src_len: u32,
        _dest: *mut *mut u8,
        _dest_len: *mut u32,
        _written: *mut u32,
        _flags: u16,
        _face_index: u16,
        _format: u16,
        _lang: u16,
        _platform: u16,
        _encoding: u16,
        _keep_list: *const u16,
        _keep_len: u16,
        _allocproc: *const c_void,
        _reallocproc: *const c_void,
        _freeproc: *const c_void,
        _reserved: *mut c_void,
    ) -> u32 {
        #[cfg(target_arch = "x86_64")]
        core::arch::naked_asm!(
            ".seh_proc {entry}",
            "push rbx",
            ".seh_pushreg rbx",
            "push rsi",
            ".seh_pushreg rsi",
            "push rdi",
            ".seh_pushreg rdi",
            "push r12",
            ".seh_pushreg r12",
            "push r13",
            ".seh_pushreg r13",
            // Five saves (40) plus shadow space (32): RSP is call-aligned,
            // and incoming stack arguments are now at entry offsets + 72.
            "sub rsp, 32",
            ".seh_stackalloc 32",
            ".seh_endprologue",
            "cmp word ptr [rsp + 136], {subset}", // entry + 64: format
            "jne 3f",
            "mov rsi, rcx", // src
            "mov ebx, edx", // ULONG src_len, zero-extended to size_t
            "mov rdi, r8", // dest
            "mov r12, r9", // dest_len
            "mov r13, [rsp + 112]", // entry + 40: written
            "mov ecx, ebx",
            "call qword ptr [rsp + 184]", // entry + 112: cdecl allocproc
            // Match C's store before the failure check and before copying a
            // source that may alias this very output slot.
            "mov [rdi], rax",
            "test rax, rax",
            "jz 4f",
            "mov rcx, [rdi]",
            "mov rdx, rsi",
            "mov r8d, ebx",
            "call qword ptr [rip + {copy}]",
            "mov [r12], ebx",
            "mov [r13], ebx",
            "xor eax, eax",
            "jmp 5f",
            "3:",
            "mov eax, {generic}",
            "jmp 5f",
            "4:",
            "mov eax, {memory}",
            "5:",
            // Canonical Windows epilogue, also recognized by the unwinder.
            "add rsp, 32",
            "pop r13",
            "pop r12",
            "pop rdi",
            "pop rsi",
            "pop rbx",
            "ret",
            ".seh_endproc",
            entry = sym mpf_CreateFontPackage,
            copy = sym native::memcpy,
            subset = const TTFCFP_SUBSET,
            generic = const ERR_GENERIC,
            memory = const ERR_MEM,
        );

        #[cfg(target_arch = "x86")]
        core::arch::naked_asm!(
            "push ebp",
            "mov ebp, esp",
            "push ebx",
            "push esi",
            "push edi",
            // Keep a stable frame while aligning calls even for a caller that
            // supplies only Win32's four-byte stack alignment. The 32 bytes
            // hold three outgoing cdecl arguments and two saved output slots.
            // There is no SEH registration: native x86 dispatch reaches the
            // caller's registration directly, without a Rust abort handler.
            "and esp, -16",
            "sub esp, 32",
            "cmp word ptr [ebp + 36], {subset}", // argument 8: format
            "jne 3f",
            "mov esi, [ebp + 8]", // src
            "mov ebx, [ebp + 12]", // src_len
            "mov edi, [ebp + 16]", // dest
            "mov eax, [ebp + 20]", // dest_len
            "mov [esp + 12], eax",
            "mov eax, [ebp + 24]", // written
            "mov [esp + 16], eax",
            "mov [esp], ebx",
            "call dword ptr [ebp + 60]", // argument 14: cdecl allocproc
            "mov [edi], eax",
            "test eax, eax",
            "jz 4f",
            "mov eax, [edi]",
            "mov [esp], eax",
            "mov [esp + 4], esi",
            "mov [esp + 8], ebx",
            "call dword ptr [{copy}]",
            "mov eax, [esp + 12]",
            "mov [eax], ebx",
            "mov eax, [esp + 16]",
            "mov [eax], ebx",
            "xor eax, eax",
            "jmp 5f",
            "3:",
            "mov eax, {generic}",
            "jmp 5f",
            "4:",
            "mov eax, {memory}",
            "5:",
            "lea esp, [ebp - 12]",
            "pop edi",
            "pop esi",
            "pop ebx",
            "pop ebp",
            "ret", // cdecl: the caller, not this function, pops its arguments
            copy = sym native::memcpy,
            subset = const TTFCFP_SUBSET,
            generic = const ERR_GENERIC,
            memory = const ERR_MEM,
        );
    }

    /// Host-test model of Wine's 17-argument ULONG __cdecl CreateFontPackage.
    ///
    /// Callback slots deliberately remain raw pointers: null/invalid callbacks
    /// are harmless on the format-error path, and realloc/free are never used.
    /// Only at the C call site is allocproc interpreted as a cdecl function.
    ///
    /// # Safety
    /// For format zero, allocproc must be callable as
    /// `void *(__cdecl *)(size_t)`. Its result must satisfy the native memcpy
    /// contract when nonnull; output pointers must permit the C stores below.
    /// As in Wine, pointers may alias, and faults are not converted to errors.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "C" fn mpf_CreateFontPackage(
        src: *const u8,
        src_len: u32,
        dest: *mut *mut u8,
        dest_len: *mut u32,
        written: *mut u32,
        _flags: u16,
        _face_index: u16,
        format: u16,
        _lang: u16,
        _platform: u16,
        _encoding: u16,
        _keep_list: *const u16,
        _keep_len: u16,
        allocproc: *const c_void,
        _reallocproc: *const c_void,
        _freeproc: *const c_void,
        _reserved: *mut c_void,
    ) -> u32 {
        if format != TTFCFP_SUBSET {
            return ERR_GENERIC;
        }

        // Do not form references/slices or validate later outputs in advance.
        // In particular src can alias the dest slot, and any output can alias
        // the copied bytes. The C assignment happens before the null check.
        unsafe {
            let allocate: unsafe extern "C" fn(usize) -> *mut c_void =
                core::mem::transmute(allocproc);
            dest.write_unaligned(allocate(src_len as usize).cast());
            if dest.read_unaligned().is_null() {
                return ERR_MEM;
            }
            // Use the native CRT call, not a Rust copy intrinsic with extra
            // pointer/alignment checks (including on the zero-length path).
            (native::memcpy)(dest.read_unaligned().cast(), src.cast(), src_len as usize);
            dest_len.write_unaligned(src_len);
            written.write_unaligned(src_len);
        }
        0
    }

    // Keep native exception dispatch outside Rust-generated frames. Even an
    // extern C-unwind wrapper can acquire an abort landing pad with panic=abort.
    // This is acledit's naked exception technique, including real x64 unwind.
    /// Unknown-signature Wine stub; retries if RaiseException returns.
    ///
    /// # Safety
    /// Enter through the native Windows ABI. A native handler may unwind out;
    /// the noncontinuable exception cannot be resumed. No arguments are read.
    #[cfg(all(windows, not(test), target_arch = "x86_64"))]
    #[unsafe(no_mangle)]
    #[unsafe(naked)]
    pub unsafe extern "C" fn mpf_MergeFontPackage() -> ! {
        core::arch::naked_asm!(
            ".seh_proc {entry}",
            // Shadow space, ULONG_PTR[2], and alignment for RaiseException.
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
            entry = sym mpf_MergeFontPackage,
            module = sym MODULE,
            function = sym MERGE,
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
    pub unsafe extern "C" fn mpf_MergeFontPackage() -> ! {
        core::arch::naked_asm!(
            // x86 SEH uses the caller's registration, not a Rust personality.
            "and esp, -16",
            "sub esp, 16",
            "mov eax, offset {module}",
            "mov [esp], eax",
            "mov eax, offset {function}",
            "mov [esp + 4], eax",
            "2:",
            "mov eax, esp",
            "push eax",
            "push {count}",
            "push {flags}",
            "push {code}",
            // The real stdcall RaiseException pops its own 16 argument bytes.
            "call dword ptr [{raise}]",
            "jmp 2b",
            module = sym MODULE,
            function = sym MERGE,
            raise = sym native::RaiseException,
            code = const EXCEPTION_WINE_STUB,
            flags = const EXCEPTION_NONCONTINUABLE,
            count = const EXCEPTION_ARGUMENT_COUNT,
        );
    }

    /// Default winecrt0 loader behavior; intentionally absent from both .defs.
    ///
    /// # Safety
    /// Arguments must be those supplied by the Windows DLL loader.
    #[cfg_attr(windows, unsafe(no_mangle))]
    pub unsafe extern "system" fn mpf_fontsub_entry(
        module: *mut c_void,
        reason: u32,
        _reserved: *mut c_void,
    ) -> i32 {
        if reason == DLL_PROCESS_ATTACH {
            // Failure must not fail attachment, matching winecrt0/dll_main.c.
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
            #[cfg_attr(target_arch = "x86", link_name = "_imp__RaiseException@16")]
            pub static RaiseException:
                unsafe extern "system-unwind" fn(u32, u32, u32, *const usize);
        }

        unsafe extern "C" {
            #[cfg_attr(target_arch = "x86_64", link_name = "__imp_memcpy")]
            // LLVM adds the leading COFF underscore to x86 static symbols.
            #[cfg_attr(target_arch = "x86", link_name = "_imp__memcpy")]
            // Called only by naked assembly; foreign exceptions pass through
            // its native frame without Rust-generated exception handling.
            pub static memcpy:
                unsafe extern "C-unwind" fn(*mut c_void, *const c_void, usize) -> *mut c_void;
        }
    }

    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    mod native {
        use core::cell::RefCell;
        use core::ffi::c_void;

        std::thread_local! {
            pub static DISABLED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
        }

        unsafe extern "system" fn disable(module: *mut c_void) -> i32 {
            DISABLED.with(|calls| calls.borrow_mut().push(module as usize));
            0
        }

        pub static DisableThreadLibraryCalls: unsafe extern "system" fn(*mut c_void) -> i32 =
            disable;

        unsafe extern "C" {
            pub fn memcpy(dest: *mut c_void, src: *const c_void, len: usize) -> *mut c_void;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use core::cell::Cell;
        use core::mem::size_of;
        use core::ptr::{dangling, dangling_mut, null, null_mut};

        std::thread_local! {
            static ALLOCATION: Cell<*mut c_void> = const { Cell::new(null_mut()) };
            static REQUEST: Cell<Option<usize>> = const { Cell::new(None) };
        }

        unsafe extern "C" fn allocate(len: usize) -> *mut c_void {
            REQUEST.with(|request| request.set(Some(len)));
            ALLOCATION.with(Cell::get)
        }

        // All ignored arguments deliberately carry unusable pointer/flag values.
        unsafe fn create(
            src: *const u8,
            len: u32,
            dest: *mut *mut u8,
            dest_len: *mut u32,
            written: *mut u32,
            format: u16,
            allocator: *const c_void,
        ) -> u32 {
            unsafe {
                mpf_CreateFontPackage(
                    src,
                    len,
                    dest,
                    dest_len,
                    written,
                    u16::MAX,
                    u16::MAX,
                    format,
                    u16::MAX,
                    u16::MAX,
                    u16::MAX,
                    dangling(),
                    u16::MAX,
                    allocator,
                    dangling(),
                    dangling(),
                    dangling_mut(),
                )
            }
        }

        fn prepare(buffer: *mut u8) -> *const c_void {
            ALLOCATION.with(|allocation| allocation.set(buffer.cast()));
            REQUEST.with(|request| request.set(None));
            allocate as *const c_void
        }

        #[test]
        fn rejected_formats_never_touch_pointers_or_call_callbacks() {
            for format in [1, 2, u16::MAX] {
                assert_eq!(
                    unsafe {
                        create(
                            null(),
                            u32::MAX,
                            null_mut(),
                            null_mut(),
                            null_mut(),
                            format,
                            null(),
                        )
                    },
                    ERR_GENERIC
                );
            }
        }

        #[test]
        fn allocation_failure_stores_null_without_touching_source_or_lengths() {
            let allocator = prepare(null_mut());
            let mut dest = dangling_mut();
            assert_eq!(
                unsafe {
                    create(
                        null(),
                        u32::MAX,
                        &raw mut dest,
                        null_mut(),
                        null_mut(),
                        0,
                        allocator,
                    )
                },
                ERR_MEM
            );
            assert!(dest.is_null());
            REQUEST.with(|request| assert_eq!(request.get(), Some(u32::MAX as usize)));
        }

        #[test]
        fn successful_copy_and_zero_length_still_use_the_cdecl_allocator() {
            for len in [0, 1, 8] {
                let source = *b"fontdata";
                let mut buffer = [0xcc; 8];
                let allocator = prepare(buffer.as_mut_ptr());
                let mut dest = null_mut();
                let mut dest_len = u32::MAX;
                let mut written = u32::MAX;
                assert_eq!(
                    unsafe {
                        create(
                            source.as_ptr(),
                            len,
                            &raw mut dest,
                            &raw mut dest_len,
                            &raw mut written,
                            0,
                            allocator,
                        )
                    },
                    0
                );
                assert_eq!(dest, buffer.as_mut_ptr());
                assert_eq!(dest_len, len);
                assert_eq!(written, len);
                assert_eq!(&buffer[..len as usize], &source[..len as usize]);
                assert!(buffer[len as usize..].iter().all(|byte| *byte == 0xcc));
                REQUEST.with(|request| assert_eq!(request.get(), Some(len as usize)));
            }
        }

        #[test]
        fn dest_slot_is_stored_before_an_aliasing_source_is_copied() {
            let mut buffer = [0; size_of::<*mut u8>()];
            let allocator = prepare(buffer.as_mut_ptr());
            let mut dest: *mut u8 = null_mut();
            let slot = &raw mut dest;
            let mut len = 0;
            assert_eq!(
                unsafe {
                    create(
                        slot.cast(),
                        buffer.len() as u32,
                        slot,
                        &raw mut len,
                        &raw mut len,
                        0,
                        allocator,
                    )
                },
                0
            );
            assert_eq!(buffer, (dest as usize).to_ne_bytes());
            assert_eq!(len as usize, buffer.len());
        }

        #[test]
        fn length_stores_follow_copy_even_when_outputs_alias_the_source_and_dest() {
            let mut source = *b"12345678";
            let original = source;
            let mut buffer = [0; 8];
            let allocator = prepare(buffer.as_mut_ptr());
            let mut dest = null_mut();
            assert_eq!(
                unsafe {
                    create(
                        source.as_ptr(),
                        8,
                        &raw mut dest,
                        source.as_mut_ptr().cast(),
                        buffer.as_mut_ptr().cast(),
                        0,
                        allocator,
                    )
                },
                0
            );
            assert_eq!(&source[..4], &8u32.to_ne_bytes());
            assert_eq!(&buffer[..4], &8u32.to_ne_bytes());
            assert_eq!(&buffer[4..], &original[4..]);
            assert_eq!(&source[4..], &original[4..]);
        }

        #[test]
        fn native_scalar_exception_and_export_contracts() {
            assert_eq!(size_of::<u32>(), 4);
            assert_eq!(size_of::<u16>(), 2);
            assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
            assert_eq!(EXCEPTION_NONCONTINUABLE, 1);
            assert_eq!(EXCEPTION_ARGUMENT_COUNT, 2);
            assert_eq!(&MODULE, b"fontsub.dll\0");
            assert_eq!(&MERGE, b"MergeFontPackage\0");
            for definition in [
                include_str!("../fontsub.def"),
                include_str!("../fontsub-i686.def"),
            ] {
                assert_eq!(
                    definition.lines().collect::<Vec<_>>(),
                    [
                        "LIBRARY fontsub.dll",
                        "EXPORTS",
                        "    CreateFontPackage=mpf_CreateFontPackage @1",
                        "    MergeFontPackage=mpf_MergeFontPackage @2 PRIVATE",
                    ]
                );
                assert!(!definition.contains("mpf_fontsub_entry"));
                assert!(!definition.contains("DllMain"));
            }
        }

        #[test]
        fn loader_disables_threads_only_on_attach_and_ignores_failure() {
            native::DISABLED.with(|calls| calls.borrow_mut().clear());
            let module = dangling_mut();
            for reason in [0, 1, 2, 3, 4, u32::MAX] {
                assert_eq!(unsafe { mpf_fontsub_entry(module, reason, null_mut()) }, 1);
            }
            native::DISABLED.with(|calls| assert_eq!(*calls.borrow(), [module as usize]));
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
