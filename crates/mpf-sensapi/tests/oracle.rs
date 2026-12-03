//! Oracle-derived vectors. Captured from the verbatim Wine C bodies, and cross-checked against
//! live Wine 11.22 (`sensapi.dll` loaded by a mingw probe under `target/sensapi-oracle/`).

use mpf_sensapi::{
    is_destination_reachable_a, is_destination_reachable_w, is_network_alive, QocInfo,
};

const SENTINEL: u32 = 0xa5a5_a5a5;

const QOC: QocInfo = QocInfo {
    size: 0,
    flags: 0xa5a5_a5a5,
    in_speed: 123,
    out_speed: 456,
};

#[test]
fn destination_reachable_a_ignores_inputs() {
    for destination in [None, Some(&b""[..]), Some(&b"\xff"[..])] {
        let mut qoc = QOC;
        assert!(
            is_destination_reachable_a(destination, Some(&mut qoc)),
            "A must return TRUE"
        );
        assert_eq!(qoc, QOC, "A must leave QOCINFO untouched");
    }
    assert!(
        is_destination_reachable_a(None, None),
        "A accepts null pointers"
    );
}

#[test]
fn destination_reachable_w_ignores_inputs() {
    for destination in [None, Some(&[][..]), Some(&[0xd800][..])] {
        let mut qoc = QOC;
        assert!(
            is_destination_reachable_w(destination, Some(&mut qoc)),
            "W must return TRUE"
        );
        assert_eq!(qoc, QOC, "W must leave QOCINFO untouched");
    }
    assert!(
        is_destination_reachable_w(None, None),
        "W accepts null pointers"
    );
}

#[test]
fn network_alive_null_pointer_is_true() {
    assert!(is_network_alive(None), "NULL flags still returns TRUE");
}

#[test]
fn network_alive_stores_lan_for_every_input() {
    for input in [0, 1, 2, 4, SENTINEL, 0xdead_beef, 0xffff_ffff] {
        let mut value = input;
        assert!(is_network_alive(Some(&mut value)), "in={input:#x}");
        assert_eq!(value, 1, "in={input:#x} must be replaced by LAN");
    }
}
