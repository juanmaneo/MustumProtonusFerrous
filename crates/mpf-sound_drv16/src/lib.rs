//! Build-contract subset of Wine's `dlls/sound.drv16`; Win16 driver behavior is not yet ported.
pub const MODULE: &str = "sound.drv16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 18;
pub const STUB_DECLARATIONS: usize = 1;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "sound.drv16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (18, 1, 1)
        );
    }
}
