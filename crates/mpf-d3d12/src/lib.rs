//! Build-contract subset of Wine `dlls/d3d12`; runtime behavior is not reimplemented.
pub const MODULE: &str = "d3d12.dll";
pub const IMPORTS: &str = "dxgi dxguid wined3d gdi32 user32 uuid win32u";
pub const EXPORT_DECLARATIONS: usize = 12;
pub const STUB_DECLARATIONS: usize = 4;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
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
