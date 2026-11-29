//! Oracle checks for `dmscript.dll` — every export resolves and returns the documented stub record.

use super::*;

#[test]
fn dll_can_unload_now_returns_s_false() {
    let hr = dll_can_unload_now();
    assert_eq!(hr, S_FALSE);
}

#[test]
fn dll_register_server_returns_s_ok() {
    let hr = dll_register_server();
    assert_eq!(hr, S_OK);
}

#[test]
fn dll_unregister_server_returns_s_ok() {
    let hr = dll_unregister_server();
    assert_eq!(hr, S_OK);
}

#[test]
fn dll_get_class_object_returns_exception_wine_stub() {
    let hr = dll_get_class_object();
    assert_eq!(hr, 0x8000_0100u32 as i32);
}
