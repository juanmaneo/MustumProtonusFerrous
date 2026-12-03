//! Edge cases from `include/sensapi.h` and `sensapi.spec`.

use mpf_sensapi::{
    is_export, is_network_alive, EXPORTS, NETWORK_ALIVE_AOL, NETWORK_ALIVE_LAN, NETWORK_ALIVE_WAN,
};

#[test]
fn constants_are_pinned() {
    assert_eq!(NETWORK_ALIVE_LAN, 1);
    assert_eq!(NETWORK_ALIVE_WAN, 2);
    assert_eq!(NETWORK_ALIVE_AOL, 4);
}

#[test]
fn network_alive_assigns_rather_than_ors() {
    let mut flags = NETWORK_ALIVE_WAN | NETWORK_ALIVE_AOL;
    assert!(is_network_alive(Some(&mut flags)));
    assert_eq!(flags, NETWORK_ALIVE_LAN, "assignment, not OR");
}

#[test]
fn export_table_is_in_spec_order() {
    assert_eq!(
        EXPORTS,
        [
            "IsDestinationReachableA",
            "IsDestinationReachableW",
            "IsNetworkAlive",
        ]
    );
}

#[test]
fn is_export_matches_only_exact_spec_names() {
    for name in EXPORTS {
        assert!(is_export(name), "{name}");
    }
    for name in [
        "",
        "IsDestinationReachable",
        "isnetworkalive",
        "IsNetworkAlive ",
        "IsNetworkAliveW",
    ] {
        assert!(!is_export(name), "{name:?} must not be an export");
    }
}
