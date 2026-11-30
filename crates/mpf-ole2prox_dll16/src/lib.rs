//! Build-contract subset of Wine's `dlls/ole2prox.dll16`.
//!
//! Wine's reference spec is a single stub entry with no source list; this
//! crate tracks that fact as a partial port, not as an implementation.

pub const MODULE: &str = "ole2prox.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const SPEC_EXPORT_DECLARATIONS: usize = 1;
pub const SPEC_STUB_DECLARATIONS: usize = 1;
pub const SOURCE_FILES: usize = 0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_stub_contract() {
        assert_eq!(MODULE, "ole2prox.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 1);
        assert_eq!(SPEC_STUB_DECLARATIONS, 1);
        assert_eq!(SOURCE_FILES, 0);
    }
}
