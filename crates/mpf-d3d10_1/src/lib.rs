//! Build-contract subset of Wine `dlls/d3d10_1`; runtime behavior is not reimplemented.
pub const MODULE: &str = "d3d10_1.dll";
pub const IMPORTS: &str = "dxguid d3d10core dxgi";
pub const EXPORT_DECLARATIONS: usize = 30;
pub const STUB_DECLARATIONS: usize = 5;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d10_1.dll");
        assert_eq!(IMPORTS, "dxguid d3d10core dxgi");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (30, 5, 1)
        );
    }
}
