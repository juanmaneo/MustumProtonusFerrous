//! cdosys defines no `DllMain`, so the built DLL links winecrt0's default
//! from `libs/winecrt0/dll_main.c`.

use mpf_cdosys::dll_main;

// `DLL_*` reason values from Wine's `include/winnt.h`.
const DLL_PROCESS_DETACH: u32 = 0;
const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_THREAD_ATTACH: u32 = 2;
const DLL_THREAD_DETACH: u32 = 3;

#[test]
fn default_dll_main_returns_true_for_every_reason() {
    for reason in [
        DLL_PROCESS_DETACH,
        DLL_PROCESS_ATTACH,
        DLL_THREAD_ATTACH,
        DLL_THREAD_DETACH,
    ] {
        assert!(dll_main(reason), "reason {reason}");
    }
}

#[test]
fn default_dll_main_does_not_inspect_unknown_reasons() {
    // Not Wine-test-derived: `dll_main.c` has no branch on `reason`, so an
    // unknown value still yields TRUE.
    assert!(dll_main(0xffff_ffff));
}
