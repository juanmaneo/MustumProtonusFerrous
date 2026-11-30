//! Build-contract subset of Wine's `dlls/msvcr70`.
//!
//! Wine selects the shared `../msvcrt` implementation for this versioned CRT;
//! the runtime exports are not reimplemented in this metadata-only crate.

pub const MODULE: &str = "msvcr70.dll";
pub const PARENT_SOURCE: &str = "../msvcrt";
pub const ARCHITECTURE: &str = "i386";
pub const SPEC_EXPORT_DECLARATIONS: usize = 836;
pub const SPEC_STUB_DECLARATIONS: usize = 26;
pub const SOURCE_FILES: usize = 39;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_makefile_and_spec_contract() {
        assert_eq!(MODULE, "msvcr70.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 836);
        assert_eq!(SPEC_STUB_DECLARATIONS, 26);
        assert_eq!(SOURCE_FILES, 39);
    }
}
