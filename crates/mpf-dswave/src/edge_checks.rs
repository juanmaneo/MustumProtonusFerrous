//! Edge checks for `dswave.dll` — HRESULT severity and factory queries.

use super::*;

#[test]
fn factory_query_rejects_unknown_iids_with_failure_severity() {
    let unknown = Guid {
        data1: u32::MAX,
        data2: u16::MAX,
        data3: u16::MAX,
        data4: [u8::MAX; 8],
    };
    assert_eq!(factory_query_interface(&unknown), E_NOINTERFACE);
    assert_eq!((E_NOINTERFACE as u32) & 0x8000_0000, 0x8000_0000);
}

#[test]
fn dll_can_unload_now_severity_bit_clear() {
    let hr = { crate::dll_can_unload_now() };
    // S_FALSE = 1, severity bit (0x8000_0000) must be clear
    assert_eq!((hr as u32) & 0x8000_0000, 0);
}

#[test]
fn dll_register_server_severity_bit_clear() {
    let hr = { crate::dll_register_server() };
    assert_eq!((hr as u32) & 0x8000_0000, 0);
}

#[test]
fn dll_unregister_server_severity_bit_clear() {
    let hr = { crate::dll_unregister_server() };
    assert_eq!((hr as u32) & 0x8000_0000, 0);
}
