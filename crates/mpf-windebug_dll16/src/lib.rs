//! Build-contract subset of Wine `dlls/windebug.dll16`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windebug.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 2;
pub const STUB_DECLARATIONS: usize = 1;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windebug.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (2, 1, 1)
        );
    }
}
