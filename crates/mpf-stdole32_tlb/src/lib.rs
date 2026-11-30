//! Build-contract subset of Wine's `dlls/stdole32.tlb`; the type library is generated from IDL.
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
