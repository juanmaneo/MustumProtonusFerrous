//! Values from `include/wldp.h` used by Wine's `dlls/wldp/tests/wldp.c`.

use mpf_wldp::*;

#[test]
fn lockdown_flags_match_the_header() {
    assert_eq!(WLDP_LOCKDOWN_UNDEFINED, 0x0);
    assert_eq!(WLDP_LOCKDOWN_CONFIG_CI_FLAG, 0x1);
    assert_eq!(WLDP_LOCKDOWN_CONFIG_CI_AUDIT_FLAG, 0x2);
    assert_eq!(WLDP_LOCKDOWN_UMCIENFORCE_FLAG, 0x4);
    assert_eq!(WLDP_LOCKDOWN_AUDIT_FLAG, 0x8);
    assert_eq!(WLDP_LOCKDOWN_EXCLUSION_FLAG, 0x10);
}

#[test]
fn host_ids_match_the_header_order() {
    let ids = [
        WldpHostId::Unknown,
        WldpHostId::Global,
        WldpHostId::Vba,
        WldpHostId::Wsh,
        WldpHostId::Powershell,
        WldpHostId::Ie,
        WldpHostId::Msi,
        WldpHostId::All,
        WldpHostId::Max,
    ];
    for (expected, id) in (0u32..).zip(ids) {
        assert_eq!(id as u32, expected, "{id:?} must keep its header value");
    }
}

#[test]
fn wine_test_sequence() {
    // Mirrors test_WldpGetLockdownPolicy and test_WldpQueryWindowsLockdownMode.
    let mut state = 0xdead_beef;
    assert_eq!(get_lockdown_policy(None, &mut state, 0), 0x1000_0000);
    assert_eq!(state, WLDP_LOCKDOWN_DEFINED_FLAG);
    let mut state = 0xdead_beef;
    assert_eq!(
        get_lockdown_policy(Some(&WldpHostInformation), &mut state, 0),
        S_OK
    );
    assert_eq!(state, WLDP_LOCKDOWN_DEFINED_FLAG);
    let mut mode = 0xdead_beef;
    assert_eq!(query_windows_lockdown_mode(&mut mode), S_OK);
    assert_eq!(mode, WLDP_WINDOWS_LOCKDOWN_MODE_UNLOCKED);
}
