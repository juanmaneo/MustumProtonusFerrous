//! Link this Windows x86/x64 archive with the matching `version[-i686].def`, a
//! kernelbase import library, kernel32, and C memory primitives (e.g. UCRT).
//! Disable automatic exports and set the PE entry point to `mpf_version_entry`
//! on x64 or `_mpf_version_entry@12` on x86 (neither is an export).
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

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-version-runtime supports Windows x86 and x86_64 only");

#[cfg(windows)]
mod imports;
#[cfg(windows)]
mod install;
#[cfg(any(windows, test))]
mod logic;
#[cfg(all(windows, any(target_arch = "x86", target_arch = "x86_64")))]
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

#[cfg(all(windows, not(test), any(target_arch = "x86", target_arch = "x86_64")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    // This is a last resort for an implementation bug, not a Win32 error path.
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}

#[cfg(test)]
mod export_tests {
    fn wine_exports() -> Vec<(&'static str, bool, Option<&'static str>)> {
        include_str!("../tests/data/version.spec")
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
            .map(|line| {
                let fields: Vec<_> = line.split_whitespace().collect();
                assert_eq!(fields.first().copied(), Some("@"));
                assert_eq!(fields.get(1).copied(), Some("stdcall"));
                let imported = fields.get(2).copied() == Some("-import");
                let declaration = fields[if imported { 3 } else { 2 }];
                let name = declaration.split('(').next().unwrap();
                let forwarder = fields
                    .iter()
                    .copied()
                    .find(|field| field.starts_with("kernel32."));
                (name, imported, forwarder)
            })
            .collect()
    }

    #[test]
    fn definition_matches_wine_spec_names_ordinals_and_implementation_kinds() {
        let rows: Vec<_> = include_str!("../version.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let exports = wine_exports();
        assert_eq!(rows.len(), exports.len());
        let mut forwarders = 0;
        for (index, (row, (name, _imported, forwarder))) in rows.iter().zip(&exports).enumerate() {
            let target = match forwarder {
                Some(target) => {
                    forwarders += 1;
                    (*target).to_owned()
                }
                None => format!("mpf_{name}"),
            };
            assert_eq!(*row, format!("{name}={target} @{}", index + 1));
        }
        assert_eq!(forwarders, 2);

        let native: Vec<_> = include_str!("../kernelbase-imports.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .collect();
        let source_imports: Vec<_> = exports
            .iter()
            .filter_map(|(name, imported, _)| if *imported { Some(*name) } else { None })
            .collect();
        let native_exports: Vec<_> = native
            .iter()
            .copied()
            .filter(|name| source_imports.contains(name))
            .collect();
        assert_eq!(native_exports, source_imports);
        assert_eq!(source_imports.len(), 12);
    }

    #[test]
    fn x86_exports_keep_ordinals_and_explicit_stdcall_byte_counts() {
        let x64: Vec<_> = include_str!("../version.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .collect();
        let x86: Vec<_> = include_str!("../version-i686.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .collect();
        let exports = wine_exports();
        let sizes = [16, 20, 20, 8, 12, 12, 8, 16, 32, 32, 32, 32, 12, 12, 16, 16];
        assert_eq!(x86.len(), sizes.len());
        assert_eq!(x64.len(), sizes.len());
        assert_eq!(exports.len(), sizes.len());
        for (index, ((row, old), (_, _, forwarder))) in
            x86.iter().zip(&x64).zip(&exports).enumerate()
        {
            let (name, _) = old.split_once('=').unwrap();
            let target = match forwarder {
                Some(target) => (*target).to_owned(),
                None => format!("mpf_{name}@{}", sizes[index]),
            };
            assert_eq!(*row, format!("{name}={target} @{}", index + 1));
        }
    }

    #[test]
    fn x86_import_libraries_keep_native_names_and_lz_stack_sizes() {
        let x64: Vec<_> = include_str!("../kernelbase-imports.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .collect();
        let x86: Vec<_> = include_str!("../kernelbase-imports-i686.def")
            .lines()
            .skip(2)
            .map(str::trim)
            .map(|entry| {
                let (name, bytes) = entry.split_once('@').unwrap();
                assert_eq!(bytes.parse::<u32>().unwrap() % 4, 0);
                name
            })
            .collect();
        assert_eq!(x86, x64);
        assert_eq!(
            include_str!("../kernel32-lz-i686.def")
                .lines()
                .skip(2)
                .map(str::trim)
                .collect::<Vec<_>>(),
            ["LZOpenFileA@12", "LZCopy@8", "LZClose@4"]
        );
    }
}
