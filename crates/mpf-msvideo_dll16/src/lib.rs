//! Build-contract subset of Wine's `dlls/msvideo.dll16`.
//!
//! Wine implements Win16 wrappers which delegate into the 32-bit Video for
//! Windows APIs; this crate records their build/spec contract only.

pub const MODULE: &str = "msvideo.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "msvfw32 version advapi32 user32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 67;
pub const SPEC_STUB_DECLARATIONS: usize = 38;
pub const SOURCE_FILES: usize = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "msvideo.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "msvfw32 version advapi32 user32");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 67);
        assert_eq!(SPEC_STUB_DECLARATIONS, 38);
        assert_eq!(SOURCE_FILES, 1);
    }
}
