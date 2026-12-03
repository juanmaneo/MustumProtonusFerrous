use std::cell::Cell;

use mpf_windows_networking_connectivity::network_information::{
    get_internet_connection_profile, NLM_CONNECTIVITY_DISCONNECTED, NLM_CONNECTIVITY_IPV4_INTERNET,
};
use mpf_windows_networking_connectivity::{HResult, E_POINTER};

#[test]
fn profile_creation_reflects_manager_state() {
    let state: Cell<Result<u32, HResult>> = Cell::new(Ok(NLM_CONNECTIVITY_DISCONNECTED));
    let manager = || state.get();

    assert!(
        get_internet_connection_profile(Ok(&manager))
            .expect("disconnected manager should succeed")
            .is_none(),
        "a disconnected manager should not produce a profile"
    );
    state.set(Ok(NLM_CONNECTIVITY_IPV4_INTERNET));
    assert!(
        get_internet_connection_profile(Ok(&manager))
            .expect("connected manager should succeed")
            .is_some(),
        "a connected manager should produce a profile"
    );
    state.set(Err(E_POINTER));
    assert_eq!(
        get_internet_connection_profile(Ok(&manager)).err(),
        Some(E_POINTER),
        "manager errors should be propagated"
    );
}
