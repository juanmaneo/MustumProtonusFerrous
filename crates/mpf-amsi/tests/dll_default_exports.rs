//! Tests for the winecrt0 default bodies that amsi.dll links in: `DllMain` from
//! `libs/winecrt0/dll_main.c`, the `-private` exports from `libs/winecrt0/dll_canunload.c`,
//! `libs/winecrt0/dll_register.c` and `libs/winecrt0/register.c`.

use mpf_amsi::{
    dll_can_unload_now, dll_main, dll_register_server, dll_unregister_server,
    wine_register_resources, wine_unregister_resources, Hresult, Registrar,
    AMSI_REGISTRY_RESOURCES, DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH, DLL_THREAD_ATTACH,
    DLL_THREAD_DETACH, E_NOINTERFACE, S_FALSE, S_OK,
};

/// `E_FAIL` from `include/winerror.h`.
const E_FAIL: Hresult = 0x8000_4005_u32 as i32;

/// Records calls and returns scripted HRESULTs in order; `S_OK` once the script runs out.
#[derive(Default)]
struct Recorder {
    script: Vec<Hresult>,
    registered: Vec<String>,
    unregistered: Vec<String>,
}

impl Recorder {
    fn with_results(script: &[Hresult]) -> Self {
        Self {
            script: script.to_vec(),
            ..Self::default()
        }
    }

    fn next_result(&mut self) -> Hresult {
        if self.script.is_empty() {
            S_OK
        } else {
            self.script.remove(0)
        }
    }
}

impl Registrar for Recorder {
    fn string_register(&mut self, script: &str) -> Hresult {
        self.registered.push(script.to_owned());
        self.next_result()
    }
    fn string_unregister(&mut self, script: &str) -> Hresult {
        self.unregistered.push(script.to_owned());
        self.next_result()
    }
}

#[test]
fn constants_match_winerror_h_and_winnt_h() {
    assert_eq!(S_FALSE, 1);
    assert_eq!(E_NOINTERFACE as u32, 0x8000_4002);
    assert_eq!(DLL_PROCESS_DETACH, 0);
    assert_eq!(DLL_PROCESS_ATTACH, 1);
    assert_eq!(DLL_THREAD_ATTACH, 2);
    assert_eq!(DLL_THREAD_DETACH, 3);
}

#[test]
fn dll_main_returns_true_for_every_reason() {
    for reason in [
        DLL_PROCESS_DETACH,
        DLL_PROCESS_ATTACH,
        DLL_THREAD_ATTACH,
        DLL_THREAD_DETACH,
    ] {
        assert!(dll_main(reason).result, "reason {reason}");
    }
}

#[test]
fn dll_main_disables_thread_library_calls_only_on_process_attach() {
    assert!(dll_main(DLL_PROCESS_ATTACH).disables_thread_library_calls);
    for reason in [DLL_PROCESS_DETACH, DLL_THREAD_ATTACH, DLL_THREAD_DETACH, 42] {
        assert!(
            !dll_main(reason).disables_thread_library_calls,
            "reason {reason}"
        );
    }
}

#[test]
fn dll_can_unload_now_always_returns_s_false() {
    assert_eq!(dll_can_unload_now(), S_FALSE);
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn amsi_has_no_registry_resources() {
    // dlls/amsi/Makefile.in lists only main.c: no WINE_REGISTRY resources.
    assert!(AMSI_REGISTRY_RESOURCES.is_empty());
}

#[test]
fn amsi_register_and_unregister_succeed_with_nothing_to_register() {
    assert_eq!(dll_register_server(), S_OK);
    assert_eq!(dll_unregister_server(), S_OK);
}

#[test]
fn no_resources_returns_s_ok_without_a_registrar() {
    assert_eq!(wine_register_resources(&[], None), S_OK);
    assert_eq!(wine_unregister_resources(&[], None), S_OK);
    let mut r = Recorder::default();
    assert_eq!(wine_register_resources(&[], Some(&mut r)), S_OK);
    assert!(r.registered.is_empty());
}

#[test]
fn resources_without_a_registrar_fail_with_e_nointerface() {
    // create_registrar() sets E_NOINTERFACE when atl100.dll or AtlCreateRegistrar is missing.
    assert_eq!(wine_register_resources(&["a"], None), E_NOINTERFACE);
    assert_eq!(wine_unregister_resources(&["a"], None), E_NOINTERFACE);
}

#[test]
fn every_resource_is_registered_in_order() {
    let mut r = Recorder::default();
    assert_eq!(
        wine_register_resources(&["a", "b", "c"], Some(&mut r)),
        S_OK
    );
    assert_eq!(r.registered, ["a", "b", "c"]);
    assert!(r.unregistered.is_empty());
}

#[test]
fn every_resource_is_unregistered_in_order() {
    let mut r = Recorder::default();
    assert_eq!(wine_unregister_resources(&["a", "b"], Some(&mut r)), S_OK);
    assert_eq!(r.unregistered, ["a", "b"]);
    assert!(r.registered.is_empty());
}

#[test]
fn enumeration_stops_at_the_first_failure_and_returns_its_hresult() {
    let mut r = Recorder::with_results(&[S_OK, E_FAIL, S_OK]);
    assert_eq!(
        wine_register_resources(&["a", "b", "c"], Some(&mut r)),
        E_FAIL
    );
    assert_eq!(r.registered, ["a", "b"]);
}

#[test]
fn non_negative_hresult_is_success_and_enumeration_continues() {
    // SUCCEEDED(hr) is hr >= 0, so S_FALSE does not stop the enumeration.
    let mut r = Recorder::with_results(&[S_FALSE, S_OK]);
    assert_eq!(wine_unregister_resources(&["a", "b"], Some(&mut r)), S_OK);
    assert_eq!(r.unregistered, ["a", "b"]);
}
