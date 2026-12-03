//! Default `DllMain` through the public API.

use mpf_msimg32::{dll_main, DllMainOutcome, DLL_PROCESS_ATTACH};

#[test]
fn attach_constant_matches_winnt_h() {
    assert_eq!(DLL_PROCESS_ATTACH, 1);
}

#[test]
fn only_attach_disables_thread_calls_and_always_returns_true() {
    for inst in [0, 4096, usize::MAX] {
        for reason in [0, 1, 2, 3, 4, u32::MAX] {
            let expected = DllMainOutcome {
                ret: true,
                disable_thread_library_calls: (reason == 1).then_some(inst),
            };
            assert_eq!(
                dll_main(inst, reason),
                expected,
                "inst {inst} reason {reason}"
            );
        }
    }
}
