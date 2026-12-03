//! Build-contract subset of Wine's `dlls/msvcr100`.
//!
//! The runtime implementation is shared from `../msvcrt`; this module captures
//! the versioned DLL identity and its export/stub inventory from Wine's inputs.

/// Module name from `Makefile.in`.
pub const MODULE: &str = "msvcr100.dll";
/// Shared runtime source directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcrt";
/// Product version from `VER_PRODUCTVERSION`.
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (10, 0, 40219, 0);
/// Non-comment, non-blank declarations in `msvcr100.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2066;
/// Stub declarations in the spec.
pub const SPEC_STUB_DECLARATIONS: usize = 313;

mod exports;

pub use exports::{resolve_export, EXPORT_ALIASES};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_version_and_spec_inventory_are_pinned() {
        assert_eq!(MODULE, "msvcr100.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(PRODUCT_VERSION, (10, 0, 40219, 0));
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2066);
        assert_eq!(SPEC_STUB_DECLARATIONS, 313);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }

    #[test]
    fn explicit_export_aliases_cover_function_data_and_forward_targets() {
        assert_eq!(EXPORT_ALIASES.len(), 555);
        assert_eq!(resolve_export("_calloc_crt"), Some("calloc"));
        assert_eq!(resolve_export("_HUGE"), Some("MSVCRT__HUGE"));
        assert_eq!(
            resolve_export("__threadhandle"),
            Some("kernel32.GetCurrentThread")
        );
    }

    #[test]
    fn unknown_exports_have_no_resolved_target() {
        assert_eq!(resolve_export("not_an_msvcr100_export"), None);
    }
}
