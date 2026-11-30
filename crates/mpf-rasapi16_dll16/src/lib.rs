//! Build-contract subset of Wine's `dlls/rasapi16.dll16`.
//!
//! The reference spec contains seven stub entries and the Makefile selects no
//! source files; this metadata-only crate does not claim RAS runtime behavior.

pub const MODULE: &str = "rasapi16.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const SPEC_EXPORT_DECLARATIONS: usize = 7;
pub const SPEC_STUB_DECLARATIONS: usize = 7;
pub const SOURCE_FILES: usize = 0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_stub_contract() {
        assert_eq!(MODULE, "rasapi16.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 7);
        assert_eq!(SPEC_STUB_DECLARATIONS, 7);
        assert_eq!(SOURCE_FILES, 0);
    }
}
