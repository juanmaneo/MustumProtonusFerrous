//! Build-contract subset of Wine's `dlls/msvcr120`.
//!
//! The runtime implementation is shared from `../msvcrt`; this module captures
//! the versioned DLL identity and its export/stub inventory from Wine's inputs.

/// Module name from `Makefile.in`.
pub const MODULE: &str = "msvcr120.dll";
/// Shared runtime source directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcrt";
/// Product version from `VER_PRODUCTVERSION`.
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (12, 0, 40664, 0);
/// Non-comment, non-blank declarations in `msvcr120.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2497;
/// Stub declarations in the spec.
pub const SPEC_STUB_DECLARATIONS: usize = 465;

/// Export aliases and forwarded targets declared by Wine's `msvcr120.spec`.
pub mod exports;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_version_and_spec_inventory_are_pinned() {
        assert_eq!(MODULE, "msvcr120.dll");
        assert_eq!(PARENT_SOURCE, "../msvcrt");
        assert_eq!(PRODUCT_VERSION, (12, 0, 40664, 0));
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2497);
        assert_eq!(SPEC_STUB_DECLARATIONS, 465);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }
}
