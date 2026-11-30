//! Build-contract subset of Wine `dlls/d3d9`; runtime behavior is not reimplemented.
pub const MODULE: &str = "d3d9.dll";
pub const IMPORTS: &str = "dxguid uuid wined3d";
pub const EXPORT_DECLARATIONS: usize = 15;
pub const STUB_DECLARATIONS: usize = 3;
pub const BUILD_INPUTS: usize = 12;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d9.dll");
        assert_eq!(IMPORTS, "dxguid uuid wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (15, 3, 12)
        );
    }
}
