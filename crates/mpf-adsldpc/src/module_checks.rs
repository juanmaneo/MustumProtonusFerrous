//! Tests for the `Makefile.in` build metadata of `dlls/adsldpc`.
//!
//! Not oracle-derived: expectations are the literal `Makefile.in` lines
//! (`MODULE = adsldpc.dll`, `EXTRADLLFLAGS = -Wb,--prefer-native`).

use super::*;

#[test]
fn module_name_is_the_makefile_module() {
    assert_eq!(MODULE_NAME, "adsldpc.dll");
}

#[test]
fn extra_dll_flags_are_the_makefile_flags() {
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--prefer-native"]);
}

#[test]
fn prefer_native_is_derived_from_the_flags() {
    assert!(prefers_native());
}

#[test]
fn every_dispatched_record_uses_the_module_name() {
    for export in EXPORTS.iter() {
        let arch = export.arch.unwrap_or(Arch::Win64);
        let record = dispatch_export(export.name, arch);
        assert_eq!(record.map(|r| r.module), Ok(MODULE_NAME));
    }
}
