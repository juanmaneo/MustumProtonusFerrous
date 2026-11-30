//! Build-contract subset of Wine's `dlls/msxml3`.
//!
//! The DOM, parser, and COM implementation is not reimplemented here. This
//! partial crate pins the module's build identity and export declarations.

pub const MODULE: &str = "msxml3.dll";
pub const IMPORTS: &str =
    "$(XSLT_PE_LIBS) $(XML2_PE_LIBS) uuid urlmon shlwapi oleaut32 ole32 user32 advapi32";
pub const SPEC_EXPORT_DECLARATIONS: usize = 11;
pub const SPEC_STUB_DECLARATIONS: usize = 7;
pub const SOURCE_FILES: usize = 40;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (8, 110, 7601, 24402);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_build_and_spec_contract() {
        assert_eq!(MODULE, "msxml3.dll");
        assert_eq!(
            IMPORTS,
            "$(XSLT_PE_LIBS) $(XML2_PE_LIBS) uuid urlmon shlwapi oleaut32 ole32 user32 advapi32"
        );
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 11);
        assert_eq!(SPEC_STUB_DECLARATIONS, 7);
        assert_eq!(SOURCE_FILES, 40);
        assert_eq!(PRODUCT_VERSION, (8, 110, 7601, 24402));
    }
}
