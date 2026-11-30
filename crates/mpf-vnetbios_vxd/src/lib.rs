//! Build-contract subset of Wine `dlls/vnetbios.vxd`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vnetbios.vxd";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "netapi32";
pub const EXPORT_DECLARATIONS: usize = 1;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vnetbios.vxd");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "netapi32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (1, 0, 1)
        );
    }
}
