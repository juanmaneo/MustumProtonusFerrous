//! Build-contract subset of Wine's `dlls/sane.ds`.
//!
//! The scanner backend and SANE protocol are not reimplemented here. This
//! crate records the data-source module's actual source and spec inventory.

pub const MODULE: &str = "sane.ds";
pub const IMPORTS: &str = "comctl32 user32 gdi32 kernelbase";
pub const SPEC_EXPORT_DECLARATIONS: usize = 1;
pub const SPEC_STUB_DECLARATIONS: usize = 0;
pub const SOURCE_FILES: usize = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_datasource_build_and_spec_contract() {
        assert_eq!(MODULE, "sane.ds");
        assert_eq!(IMPORTS, "comctl32 user32 gdi32 kernelbase");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 1);
        assert_eq!(SPEC_STUB_DECLARATIONS, 0);
        assert_eq!(SOURCE_FILES, 8);
    }
}
