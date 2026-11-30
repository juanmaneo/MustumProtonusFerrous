//! Build-contract subset of Wine `dlls/wineps16.drv16`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wineps16.drv16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "winspool";
pub const EXPORT_DECLARATIONS: usize = 4;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wineps16.drv16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "winspool");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (4, 0, 1)
        );
    }
}
