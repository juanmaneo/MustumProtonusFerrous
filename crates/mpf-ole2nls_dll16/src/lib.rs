//! Build-contract subset of Wine's `dlls/ole2nls.dll16`.
//!
//! The internationalization functions are not reimplemented in this crate;
//! the versioned Win16 module and its source/spec inventory are captured.

pub const MODULE: &str = "ole2nls.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const SPEC_EXPORT_DECLARATIONS: usize = 11;
pub const SPEC_STUB_DECLARATIONS: usize = 2;
pub const SOURCE_FILES: usize = 1;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (2, 10, 3050, 1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "ole2nls.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 11);
        assert_eq!(SPEC_STUB_DECLARATIONS, 2);
        assert_eq!(SOURCE_FILES, 1);
        assert_eq!(PRODUCT_VERSION, (2, 10, 3050, 1));
    }
}
