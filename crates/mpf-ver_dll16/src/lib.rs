//! Build-contract subset of Wine `dlls/ver.dll16`; runtime behavior is not reimplemented.
pub const MODULE: &str = "ver.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "version lz32";
pub const EXPORT_DECLARATIONS: usize = 9;
pub const STUB_DECLARATIONS: usize = 1;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "ver.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "version lz32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (9, 1, 1)
        );
    }
}
