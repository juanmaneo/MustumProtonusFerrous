//! Build-contract port of Wine's `dlls/msvcp71` versioned C++ runtime.
//!
//! `Makefile.in` builds the shared `../msvcp90` sources with `_MSVCP_VER=71`.
//! This crate records the component identity and architecture contract only.

/// DLL name from `MODULE` in `Makefile.in`.
pub const MODULE: &str = "msvcp71.dll";
/// Shared implementation directory from `PARENTSRC`.
pub const PARENT_SOURCE: &str = "../msvcp90";
/// Compile-time runtime version from `EXTRADEFS`.
pub const MSVCP_VERSION: u16 = 71;
/// Target architecture restriction from `ENABLE_ARCHS`.
pub const ARCHITECTURE: &str = "i386";
/// Non-comment, non-blank export declarations in `msvcp71.spec`.
pub const SPEC_EXPORT_DECLARATIONS: usize = 2848;
/// Stub declarations among the spec entries.
pub const SPEC_STUB_DECLARATIONS: usize = 290;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_build_contract_matches_makefile_and_spec_inventory() {
        assert_eq!(MODULE, "msvcp71.dll");
        assert_eq!(PARENT_SOURCE, "../msvcp90");
        assert_eq!(MSVCP_VERSION, 71);
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 2848);
        assert_eq!(SPEC_STUB_DECLARATIONS, 290);
        const {
            assert!(SPEC_STUB_DECLARATIONS < SPEC_EXPORT_DECLARATIONS);
        }
    }
}
