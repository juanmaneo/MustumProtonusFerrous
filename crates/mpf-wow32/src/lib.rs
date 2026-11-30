//! Build-contract subset of Wine `dlls/wow32`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wow32.dll";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "kernel";
pub const EXPORT_DECLARATIONS: usize = 17;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wow32.dll");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "kernel");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (17, 0, 0)
        );
    }
}
