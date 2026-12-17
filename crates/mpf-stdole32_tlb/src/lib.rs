//! Portable build-contract constants for Wine 11.22 `dlls/stdole32.tlb`.
//!
//! These constants describe the module and its single IDL input; they do not
//! generate a typelib or prove native PE, resource, loader or COM compatibility.
//! The separate [source-derived generator](../../mpf-stdole32-runtime/src/lib.rs)
//! emits the Win32 SLTG payload and resources for both native PE wrappers.
//! See its [porting contract](../../mpf-stdole32-runtime/PORTING.md) and
//! [independent live oracle](../../mpf-stdole32-runtime/tests/README.md) for the
//! source pin, builds and x86/x64 runtime evidence. This model supplies no COM
//! implementation; OS Automation and loader/resource APIs remain dependencies.
pub const MODULE: &str = "stdole32.tlb";
pub const IDL_SOURCE: &str = "std_ole_v1.idl";
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "stdole32.tlb");
        assert_eq!(IDL_SOURCE, "std_ole_v1.idl");
        assert_eq!(BUILD_INPUTS, 1);
    }
}
