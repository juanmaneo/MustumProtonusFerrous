//! Build-contract subset of Wine `dlls/vcomp90`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vcomp90.dll";
pub const EXPORT_DECLARATIONS: usize = 112;
pub const STUB_DECLARATIONS: usize = 8;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vcomp90.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (112, 8, 0)
        );
    }
}
