//! Edge checks for `mfasfsrcsnk.dll` — severity bits and special returns.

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
