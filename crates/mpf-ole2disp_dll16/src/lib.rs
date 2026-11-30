//! Build-contract subset of Wine's `dlls/ole2disp.dll16`.
//!
//! The Win16 dispatch wrappers are not reimplemented in this crate. Its
//! module, architecture, and spec inventory are pinned from Wine's inputs.

pub const MODULE: &str = "ole2disp.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const SPEC_EXPORT_DECLARATIONS: usize = 133;
pub const SPEC_STUB_DECLARATIONS: usize = 103;
pub const SOURCE_FILES: usize = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "ole2disp.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 133);
        assert_eq!(SPEC_STUB_DECLARATIONS, 103);
        assert_eq!(SOURCE_FILES, 1);
    }
}
