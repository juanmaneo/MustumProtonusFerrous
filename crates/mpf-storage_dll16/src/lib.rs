//! Build-contract subset of Wine's `dlls/storage.dll16`; Win16 storage exports are not implemented here.
pub const MODULE: &str = "storage.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "uuid ole32";
pub const EXPORT_DECLARATIONS: usize = 40;
pub const STUB_DECLARATIONS: usize = 19;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "storage.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "uuid ole32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (40, 19, 1)
        );
    }
}
