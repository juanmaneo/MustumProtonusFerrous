//! Build-contract subset of Wine's `dlls/system.drv16`; Win16 driver behavior is not yet ported.
pub const MODULE: &str = "system.drv16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 11;
pub const STUB_DECLARATIONS: usize = 1;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "system.drv16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (11, 1, 1)
        );
    }
}
