//! Build-contract subset of Wine's `dlls/stress.dll16`; only spec/build metadata is captured.
pub const MODULE: &str = "stress.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 14;
pub const STUB_DECLARATIONS: usize = 3;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "stress.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (14, 3, 1)
        );
    }
}
