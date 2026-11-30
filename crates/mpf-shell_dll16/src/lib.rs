//! Build-contract subset of Wine's `dlls/shell.dll16`.
//!
//! Win16 shell wrappers are not reimplemented here; this crate pins the
//! module/import contract and the spec inventory from the reference tree.

pub const MODULE: &str = "shell.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "shell32 user32 gdi32 advapi32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 28;
pub const SPEC_STUB_DECLARATIONS: usize = 2;
pub const SOURCE_FILES: usize = 1;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (4, 0, 0, 0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "shell.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "shell32 user32 gdi32 advapi32");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 28);
        assert_eq!(SPEC_STUB_DECLARATIONS, 2);
        assert_eq!(SOURCE_FILES, 1);
        assert_eq!(PRODUCT_VERSION, (4, 0, 0, 0));
    }
}
