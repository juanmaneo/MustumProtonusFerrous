//! Build-contract subset of Wine's `dlls/msvcr80`.
//!
//! Wine shares the `../msvcrt` runtime sources. This crate records the module and spec inventory,
//! plus the explicit export aliases declared by the spec; it does not implement the runtime.

mod exports;

pub use exports::{resolve_export, ExportTarget, EXPORT_TARGETS};

pub const MODULE: &str = "msvcr80.dll";
pub const PARENT_SOURCE: &str = "../msvcrt";
pub const SPEC_EXPORT_DECLARATIONS: usize = 1596;
pub const SPEC_STUB_DECLARATIONS: usize = 154;
pub const SOURCE_FILES: usize = 40;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_makefile_and_spec_contract() {
        assert_eq!(MODULE, "msvcr80.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 1596);
        assert_eq!(SPEC_STUB_DECLARATIONS, 154);
        assert_eq!(SOURCE_FILES, 40);
    }
}
