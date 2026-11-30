//! Build-contract subset of Wine's `dlls/ole2conv.dll16`.
//!
//! The reference DLL exposes only stub spec entries and has no source list;
//! this crate records that contract without claiming runtime behavior.

pub const MODULE: &str = "ole2conv.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const SPEC_EXPORT_DECLARATIONS: usize = 7;
pub const SPEC_STUB_DECLARATIONS: usize = 7;
pub const SOURCE_FILES: usize = 0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_stub_contract() {
        assert_eq!(MODULE, "ole2conv.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 7);
        assert_eq!(SPEC_STUB_DECLARATIONS, 7);
        assert_eq!(SOURCE_FILES, 0);
    }
}
