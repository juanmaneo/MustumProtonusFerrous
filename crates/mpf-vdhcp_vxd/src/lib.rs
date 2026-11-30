//! Build-contract subset of Wine `dlls/vdhcp.vxd`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vdhcp.vxd";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const EXPORT_DECLARATIONS: usize = 1;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vdhcp.vxd");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (1, 0, 1)
        );
    }
}
