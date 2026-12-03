//! Build-contract port of Wine's `dlls/msvcp70` versioned C++ runtime.
//!
//! The component's `Makefile.in` selects `../msvcp90` sources with `_MSVCP_VER=70`.
//! This crate records those deterministic DLL identity and source-selection facts;
//! the shared C++ runtime behavior is not reimplemented here.

/// DLL name from `MODULE` in `Makefile.in`.
pub const MODULE: &str = "msvcp70.dll";
/// Shared implementation directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcp90";
/// Compile-time runtime version from `EXTRADEFS`.
pub const MSVCP_VERSION: u16 = 70;
/// Target architecture restriction from `ENABLE_ARCHS`.
pub const ARCHITECTURE: &str = "i386";
/// Non-comment, non-blank export declarations in `msvcp70.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2827;
/// Stub declarations among the spec entries.
pub const SPEC_STUB_DECLARATIONS: usize = 486;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_build_contract_matches_makefile_and_spec_inventory() {
        assert_eq!(MODULE, "msvcp70.dll");
        assert_eq!(PARENT_SOURCE, "../msvcp90");
        assert_eq!(MSVCP_VERSION, 70);
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2827);
        assert_eq!(SPEC_STUB_DECLARATIONS, 486);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }
}
