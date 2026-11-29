//! Edge checks for `dmband.dll` — severity bits and special returns.

#[test]
fn dll_can_unload_now_severity_bit_clear() {
    let hr = { crate::dll_can_unload_now() };
    // S_FALSE = 1, severity bit (0x8000_0000) must be clear (it's a success code)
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
