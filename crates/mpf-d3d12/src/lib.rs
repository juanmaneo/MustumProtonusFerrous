//! Portable behavior slice and build-contract subset of Wine `dlls/d3d12`.
//!
//! The modeled API behavior is limited to the deterministic `D3D12GetInterface` failure path.
pub const MODULE: &str = "d3d12.dll";
pub const IMPORTS: &str = "dxgi dxguid wined3d gdi32 user32 uuid win32u";
pub const EXPORT_DECLARATIONS: usize = 12;
pub const STUB_DECLARATIONS: usize = 4;
pub const BUILD_INPUTS: usize = 1;

/// `HRESULT` represented by its 32-bit pattern.
pub type HResult = u32;

/// The `E_NOINTERFACE` result returned by Wine's `D3D12GetInterface`.
pub const E_NOINTERFACE: HResult = 0x8000_4002;

/// Models the deterministic failure behavior of `D3D12GetInterface`.
///
/// Wine's `dlls/d3d12/d3d12_main.c` clears `*out` when the output pointer is non-null, then
/// returns `E_NOINTERFACE`. `None` represents a null output pointer. The CLSID and IID inputs are
/// omitted because the implementation ignores them.
pub fn d3d12_get_interface(out: Option<&mut *mut std::ffi::c_void>) -> HResult {
    if let Some(out) = out {
        *out = std::ptr::null_mut();
    }

    E_NOINTERFACE
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::c_void;

    #[test]
    fn get_interface_clears_output_and_returns_no_interface() {
        let mut value = std::ptr::dangling_mut::<c_void>();

        assert_eq!(d3d12_get_interface(Some(&mut value)), E_NOINTERFACE);
        assert!(value.is_null());
    }

    #[test]
    fn get_interface_accepts_null_output_and_returns_no_interface() {
        assert_eq!(d3d12_get_interface(None), E_NOINTERFACE);
    }

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d12.dll");
        assert_eq!(IMPORTS, "dxgi dxguid wined3d gdi32 user32 uuid win32u");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (12, 4, 1)
        );
    }
}
