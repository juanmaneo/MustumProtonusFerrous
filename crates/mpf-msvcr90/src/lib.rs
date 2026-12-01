//! Build-contract subset of Wine's `dlls/msvcr90`.
//!
//! Wine shares the `../msvcrt` runtime sources; this crate records the module
//! and spec inventory without claiming to implement the runtime exports.

pub const MODULE: &str = "msvcr90.dll";
pub const PARENT_SOURCE: &str = "../msvcrt";
pub const SPEC_EXPORT_DECLARATIONS: usize = 1568;
pub const SPEC_STUB_DECLARATIONS: usize = 142;
pub const SOURCE_FILES: usize = 40;

mod forwarders;

pub use forwarders::{resolve_export_target, ExportTarget, EXPORT_TARGETS};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_makefile_and_spec_contract() {
        assert_eq!(MODULE, "msvcr90.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 1568);
        assert_eq!(SPEC_STUB_DECLARATIONS, 142);
        assert_eq!(SOURCE_FILES, 40);
    }
}
