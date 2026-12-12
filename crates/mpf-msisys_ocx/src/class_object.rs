//! `DllGetClassObject` from `dlls/msisys.ocx/msisys.c`.

/// `HRESULT`, as a signed 32-bit value so that a set severity bit makes it negative.
pub type Hresult = i32;

/// `CLASS_E_CLASSNOTAVAILABLE` from `include/winerror.h`.
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;

/// `DllGetClassObject`. The Wine body ignores all three pointer arguments, leaves `ppv` untouched,
/// and always returns `CLASS_E_CLASSNOTAVAILABLE`.
pub fn dll_get_class_object(
    _pclsid: *const std::ffi::c_void,
    _piid: *const std::ffi::c_void,
    _ppv: *mut *mut std::ffi::c_void,
) -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}
