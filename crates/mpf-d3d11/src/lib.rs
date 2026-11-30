//! Build-contract subset of Wine `dlls/d3d11`; runtime behavior is not reimplemented.
pub const MODULE: &str = "d3d11.dll";
pub const IMPORTS: &str = "dxguid uuid dxgi wined3d";
pub const EXPORT_DECLARATIONS: usize = 45;
pub const STUB_DECLARATIONS: usize = 33;
pub const BUILD_INPUTS: usize = 11;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d11.dll");
        assert_eq!(IMPORTS, "dxguid uuid dxgi wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (45, 33, 11)
        );
    }
}
