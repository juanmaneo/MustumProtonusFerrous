//! Edge checks for `dmband.dll` — HRESULT severity and factory failure behavior.

use super::*;

#[test]
fn factory_failures_have_the_failure_severity_bit_set() {
    let unknown = Guid {
        data1: u32::MAX,
        data2: u16::MAX,
        data3: u16::MAX,
        data4: [u8::MAX; 8],
    };
    assert_eq!(
        dll_get_class_object(&unknown, &IID_ICLASSFACTORY),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        (CLASS_E_CLASSNOTAVAILABLE as u32) & 0x8000_0000,
        0x8000_0000
    );
    assert_eq!((E_NOINTERFACE as u32) & 0x8000_0000, 0x8000_0000);
}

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
