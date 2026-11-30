//! Build-contract subset of Wine's `dlls/ole2.dll16`.
//!
//! The Win16 OLE API wrappers and memory-lock-bytes implementation are not
//! ported in this crate yet; build and export metadata are pinned here.

pub const MODULE: &str = "ole2.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "uuid ole32 user32 gdi32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 154;
pub const SPEC_STUB_DECLARATIONS: usize = 79;
pub const SOURCE_FILES: usize = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "ole2.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "uuid ole32 user32 gdi32");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 154);
        assert_eq!(SPEC_STUB_DECLARATIONS, 79);
        assert_eq!(SOURCE_FILES, 2);
    }
}
