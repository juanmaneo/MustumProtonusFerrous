//! Build-contract subset of Wine `dlls/winnls.dll16`; runtime behavior is not reimplemented.
pub const MODULE: &str = "winnls.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "winnls32";
pub const EXPORT_DECLARATIONS: usize = 28;
pub const STUB_DECLARATIONS: usize = 26;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winnls.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "winnls32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (28, 26, 1)
        );
    }
}
