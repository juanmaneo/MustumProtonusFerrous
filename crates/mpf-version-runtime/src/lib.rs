//! Link this Windows x64 archive with `version.def`, a kernelbase import library,
//! kernel32, and C memory primitives (e.g. UCRT). The PE linker must set
//! `mpf_version_entry` as the entry point and disable automatic exports.
//!
//! The runtime has no Rust allocator, CRT initialization, MPF dependencies, or
//! thread-local state. Non-Windows builds are inert apart from unit tests.
//!
//! Safety boundaries relative to Wine 11.22 `dlls/version/version.c`:
//! - joined ANSI paths must fit 259 bytes plus NUL; unsupported source,
//!   destination/temp, and current paths return CANNOTREADSRC, CANNOTCREATE,
//!   and CANNOTDELETECUR respectively;
//! - heap buffers are explicitly initialized before Rust reads them. In
//!   particular W's uninitialized temporary buffer becomes an empty string,
//!   never a conversion of the caller's temporary name;
//! - W's known-size internal allocation cannot take A's one-byte overflow;
//! - A retains the reference's equal-capacity NUL write, requiring actual
//!   caller backing for that extra byte (see the export's safety contract).
//!
//! These choices do not claim parity with Wine's undefined/heap-garbage cases.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(target_arch = "x86_64")))]
compile_error!("mpf-version-runtime currently supports Windows x86_64 only");

#[cfg(windows)]
mod imports;
#[cfg(windows)]
mod install;
#[cfg(any(windows, test))]
mod logic;
#[cfg(all(windows, target_arch = "x86_64"))]
mod thunks;

#[cfg(windows)]
pub use install::{mpf_VerInstallFileA, mpf_VerInstallFileW};

/// DLL entry point, not a PE export. No Rust runtime initialization is needed.
///
/// # Safety
/// `module` must be the module handle supplied by the Windows DLL loader.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn mpf_version_entry(
    module: *mut core::ffi::c_void,
    reason: u32,
    _reserved: *mut core::ffi::c_void,
) -> i32 {
    if reason == 1 {
        // No TLS or thread notifications are used. Failure does not fail attach.
        unsafe { (imports::DisableThreadLibraryCalls)(module) };
    }
    1
}

#[cfg(all(windows, not(test), target_arch = "x86_64"))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    // This is a last resort for an implementation bug, not a Win32 error path.
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}

#[cfg(test)]
mod export_tests {
    #[test]
    fn definition_has_exact_names_ordinals_and_only_two_forwarders() {
        let rows: Vec<_> = include_str!("../version.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let names = [
            "GetFileVersionInfoA",
            "GetFileVersionInfoExA",
            "GetFileVersionInfoExW",
            "GetFileVersionInfoSizeA",
            "GetFileVersionInfoSizeExA",
            "GetFileVersionInfoSizeExW",
            "GetFileVersionInfoSizeW",
            "GetFileVersionInfoW",
            "VerFindFileA",
            "VerFindFileW",
            "VerInstallFileA",
            "VerInstallFileW",
            "VerLanguageNameA",
            "VerLanguageNameW",
            "VerQueryValueA",
            "VerQueryValueW",
        ];
        assert_eq!(rows.len(), names.len());
        for (index, (row, name)) in rows.iter().zip(names).enumerate() {
            let target = if matches!(index, 12 | 13) {
                "kernel32."
            } else {
                "mpf_"
            };
            assert_eq!(*row, format!("{name}={target}{name} @{}", index + 1));
        }
        let native: Vec<_> = include_str!("../kernelbase-imports.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .collect();
        for name in names {
            if !name.starts_with("VerInstall") && !name.starts_with("VerLanguage") {
                assert!(native.contains(&name), "missing kernelbase import {name}");
            }
        }
        assert!(!native.iter().any(|name| name.starts_with("VerInstall")));
    }
}
