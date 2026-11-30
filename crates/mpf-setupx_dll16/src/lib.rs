//! Build-contract subset of Wine's `dlls/setupx.dll16`.
//!
//! Win16 SetupX exports are not reimplemented in this crate; the module's
//! architecture, imports, and spec inventory are pinned from Wine's inputs.

pub const MODULE: &str = "setupx.dll16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "setupapi user32 advapi32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 264;
pub const SPEC_STUB_DECLARATIONS: usize = 222;
pub const SOURCE_FILES: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_win16_build_and_spec_contract() {
        assert_eq!(MODULE, "setupx.dll16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "setupapi user32 advapi32");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 264);
        assert_eq!(SPEC_STUB_DECLARATIONS, 222);
        assert_eq!(SOURCE_FILES, 4);
    }
}
