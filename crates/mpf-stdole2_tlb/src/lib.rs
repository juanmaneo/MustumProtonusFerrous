//! Build-contract subset of Wine's `dlls/stdole2.tlb`; the type library is generated from IDL.
pub const MODULE: &str = "stdole2.tlb";
pub const IDL_SOURCE: &str = "stdole2.idl";
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "stdole2.tlb");
        assert_eq!(IDL_SOURCE, "stdole2.idl");
        assert_eq!(BUILD_INPUTS, 1);
    }
}
