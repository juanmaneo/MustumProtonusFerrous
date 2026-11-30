//! Build-contract subset of Wine's `dlls/olesvr.dll16`.
//!
//! The Win16 server API source is not reimplemented here. This crate captures
//! its module/import contract and current spec declaration counts.

pub const MODULE: &str = "olesvr.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "gdi32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 22;
pub const SPEC_STUB_DECLARATIONS: usize = 13;
pub const SOURCE_FILES: usize = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "olesvr.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "gdi32");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 22);
        assert_eq!(SPEC_STUB_DECLARATIONS, 13);
        assert_eq!(SOURCE_FILES, 1);
    }
}
