//! Build-contract subset of Wine `dlls/w32sys.dll16`; runtime behavior is not reimplemented.
pub const MODULE: &str = "w32sys.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 11;
pub const STUB_DECLARATIONS: usize = 6;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "w32sys.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (11, 6, 1)
        );
    }
}
