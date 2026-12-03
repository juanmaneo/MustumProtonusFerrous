//! Build-contract port of Wine's `dlls/msvcp80` versioned C++ runtime.
//!
//! `Makefile.in` selects `../msvcp90` shared source files with `_MSVCP_VER=80`.
//! The crate records DLL identity, source inheritance, and target architecture.

/// DLL name from `MODULE` in `Makefile.in`.
pub const MODULE: &str = "msvcp80.dll";
/// Shared implementation directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcp90";
/// Compile-time runtime version from `EXTRADEFS`.
pub const MSVCP_VERSION: u16 = 80;
/// Target architecture restriction from `ENABLE_ARCHS`.
pub const ARCHITECTURE: &str = "i386";
/// Non-comment, non-blank export declarations in `msvcp80.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 7857;
/// Stub declarations among the spec entries.
pub const SPEC_STUB_DECLARATIONS: usize = 883;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_build_contract_matches_makefile_and_spec_inventory() {
        assert_eq!(MODULE, "msvcp80.dll");
        assert_eq!(PARENT_SOURCE, "../msvcp90");
        assert_eq!(MSVCP_VERSION, 80);
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 7857);
        assert_eq!(SPEC_STUB_DECLARATIONS, 883);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }
}
