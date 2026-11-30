//! Build-contract subset of Wine `dlls/d3d10`; runtime behavior is not reimplemented.
pub const MODULE: &str = "d3d10.dll";
pub const IMPORTS: &str = "uuid d3d10core d3dcompiler_39 dxgi wined3d";
pub const EXPORT_DECLARATIONS: usize = 29;
pub const STUB_DECLARATIONS: usize = 4;
pub const BUILD_INPUTS: usize = 7;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d10.dll");
        assert_eq!(IMPORTS, "uuid d3d10core d3dcompiler_39 dxgi wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (29, 4, 7)
        );
    }
}
