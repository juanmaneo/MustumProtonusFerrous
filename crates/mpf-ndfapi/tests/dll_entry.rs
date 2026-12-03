//! Entry-point behaviour of ndfapi.dll, from the disassembly of the Wine 11.22 build
//! (`DllCanUnloadNow`: `mov eax,1; ret`; `DllMain`: on reason 1 calls
//! `DisableThreadLibraryCalls`, every reason returns 1).

use mpf_ndfapi::*;

#[test]
fn can_unload_now_returns_s_false() {
    assert_eq!(
        dll_can_unload_now(),
        1,
        "DllCanUnloadNow must return S_FALSE so the DLL is never unloaded"
    );
}

#[test]
fn register_server_without_resources_returns_s_ok() {
    // Oracle: Wine-built ndfapi.dll, DllRegisterServer -> 0x00000000 (probe run 2026-12-03).
    assert_eq!(
        dll_register_server(),
        0,
        "DllRegisterServer with no WINE_REGISTRY resources must return S_OK"
    );
}

#[test]
fn unregister_server_without_resources_returns_s_ok() {
    // Oracle: Wine-built ndfapi.dll, DllUnregisterServer -> 0x00000000 (probe run 2026-12-03).
    assert_eq!(
        dll_unregister_server(),
        0,
        "DllUnregisterServer with no WINE_REGISTRY resources must return S_OK"
    );
}

#[test]
fn constants_match_windows_headers() {
    assert_eq!(S_OK, 0, "S_OK must be 0");
    assert_eq!(S_FALSE, 1, "S_FALSE must be 1");
    assert_eq!(DLL_PROCESS_ATTACH, 1, "DLL_PROCESS_ATTACH must be 1");
}

#[test]
fn dll_main_attach_disables_thread_calls_and_returns_true() {
    assert_eq!(
        dll_main(DLL_PROCESS_ATTACH),
        DllMainOutcome {
            disabled_thread_calls: true,
            result: true,
        },
        "attach must call DisableThreadLibraryCalls and return TRUE"
    );
}

#[test]
fn dll_main_other_reasons_only_return_true() {
    for reason in [0, 2, 3, 99] {
        assert_eq!(
            dll_main(reason),
            DllMainOutcome {
                disabled_thread_calls: false,
                result: true,
            },
            "reason {reason} must only return TRUE"
        );
    }
}
