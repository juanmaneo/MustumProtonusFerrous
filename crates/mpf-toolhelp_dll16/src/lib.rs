//! Build-contract subset of Wine's `dlls/toolhelp.dll16`; Win16 toolhelp APIs are not yet ported.
pub const MODULE: &str = "toolhelp.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 37;
pub const STUB_DECLARATIONS: usize = 5;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "toolhelp.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (37, 5, 1)
        );
    }
}
