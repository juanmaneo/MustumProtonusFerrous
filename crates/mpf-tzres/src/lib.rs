//! Build-contract subset of Wine's `dlls/tzres`; timezone resources are compiled from a resource script.
//!
//! The native x86/x64 data-only DLL lives in `mpf-tzres-runtime`; see its
//! [porting notes](../../mpf-tzres-runtime/PORTING.md).
pub const MODULE: &str = "tzres.dll";
pub const RESOURCE_SOURCE: &str = "tzres.rc";
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "tzres.dll");
        assert_eq!(RESOURCE_SOURCE, "tzres.rc");
        assert_eq!(BUILD_INPUTS, 1);
    }
}
