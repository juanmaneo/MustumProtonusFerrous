//! Build-contract subset of Wine `dlls/vwin32.vxd`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vwin32.vxd";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "kernel";
pub const EXPORT_DECLARATIONS: usize = 2;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vwin32.vxd");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "kernel");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (2, 0, 1)
        );
    }
}
