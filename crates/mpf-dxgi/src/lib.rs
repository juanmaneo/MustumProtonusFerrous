//! Build-contract subset of Wine `dlls/dxgi`; runtime behavior is not reimplemented.
pub const MODULE: &str = "dxgi.dll";
pub const IMPORTS: &str = "gdi32 dxguid uuid wined3d user32 win32u";
pub const EXPORT_DECLARATIONS: usize = 6;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 8;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "dxgi.dll");
        assert_eq!(IMPORTS, "gdi32 dxguid uuid wined3d user32 win32u");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (6, 0, 8)
        );
    }
}
