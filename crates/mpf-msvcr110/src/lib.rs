//! Build-contract subset of Wine's `dlls/msvcr110`.
//!
//! The runtime implementation is shared from `../msvcrt`; this module captures
//! the versioned DLL identity and its export/stub inventory from Wine's inputs.

mod exports;

pub use exports::{resolve_export, ExportTarget, EXPORT_TARGETS};

/// Module name from `Makefile.in`.
pub const MODULE: &str = "msvcr110.dll";
/// Shared runtime source directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcrt";
/// Product version from `VER_PRODUCTVERSION`.
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (11, 0, 61030, 0);
/// Non-comment, non-blank declarations in `msvcr110.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2253;
/// Stub declarations in the spec.
pub const SPEC_STUB_DECLARATIONS: usize = 402;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_version_and_spec_inventory_are_pinned() {
        assert_eq!(MODULE, "msvcr110.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(PRODUCT_VERSION, (11, 0, 61030, 0));
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2253);
        assert_eq!(SPEC_STUB_DECLARATIONS, 402);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }

    #[test]
    fn spec_aliases_resolve_across_export_kinds() {
        assert_eq!(EXPORT_TARGETS.len(), 640);
        assert_eq!(
            resolve_export("??0?$_SpinWait@$00@details@Concurrency@@QAA@P6AXXZ@Z"),
            Some("SpinWait_ctor_yield")
        );
        assert_eq!(resolve_export("__argc"), Some("MSVCRT___argc"));
        assert_eq!(resolve_export("_calloc_crt"), Some("calloc"));
        assert_eq!(resolve_export("malloc"), None);
        assert_eq!(resolve_export("not_a_msvcr110_export"), None);
    }
}
