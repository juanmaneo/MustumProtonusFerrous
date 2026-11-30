/// `_ATL_VER_90` from Wine's `include/atlbase.h`.
pub const ATL_VER_90: u32 = 0x0900;

/// `E_NOTIMPL` from `include/winerror.h`.
pub const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;

/// `AtlGetVersion` returns `_ATL_VER` without interpreting its reserved pointer.
pub fn atl_get_version(_reserved: usize) -> u32 {
    ATL_VER_90
}

/// Wine's ATL implementation reports this API as a stub and returns `E_NOTIMPL` for either
/// setting. The input is an 8-bit C++ `bool` in the exported ABI.
pub fn atl_set_per_user_registration(_enabled: bool) -> i32 {
    E_NOTIMPL
}

/// `AtlGetPerUserRegistration` writes FALSE and succeeds.
pub fn atl_get_per_user_registration(enabled: &mut bool) -> i32 {
    *enabled = false;
    0
}
