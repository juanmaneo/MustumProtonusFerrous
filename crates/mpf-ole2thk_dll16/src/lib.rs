//! Build-contract subset of Wine's `dlls/ole2thk.dll16`.
//!
//! All six declarations in the Win16 spec are stubs and no sources are built;
//! this partial crate records the reference contract only.

pub const MODULE: &str = "ole2thk.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const SPEC_EXPORT_DECLARATIONS: usize = 6;
pub const SPEC_STUB_DECLARATIONS: usize = 6;
pub const SOURCE_FILES: usize = 0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_stub_contract() {
        assert_eq!(MODULE, "ole2thk.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 6);
        assert_eq!(SPEC_STUB_DECLARATIONS, 6);
        assert_eq!(SOURCE_FILES, 0);
    }
}
