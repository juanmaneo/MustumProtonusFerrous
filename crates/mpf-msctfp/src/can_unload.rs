use crate::register::{Hresult, S_OK};

/// `S_FALSE` from `include/winerror.h`.
pub const S_FALSE: Hresult = 1;

/// `NdrDllCanUnloadNow` from `dlls/rpcrt4/cpsf.c`, which `DllCanUnloadNow` returns for the
/// factory (`DLLCANUNLOADNOW` in `include/rpcproxy.h`). `ref_count` is the factory's `RefCount`.
pub fn dll_can_unload_now(ref_count: u32) -> Hresult {
    if ref_count != 0 {
        S_FALSE
    } else {
        S_OK
    }
}
