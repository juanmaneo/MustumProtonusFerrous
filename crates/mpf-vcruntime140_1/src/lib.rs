//! Build-contract subset of Wine `dlls/vcruntime140_1`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vcruntime140_1.dll";
pub const ARCHITECTURE: &str = "x86_64 arm64ec";
pub const IMPORTS: &str = "vcruntime140";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 4;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vcruntime140_1.dll");
        assert_eq!(ARCHITECTURE, "x86_64 arm64ec");
        assert_eq!(IMPORTS, "vcruntime140");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 2, 4)
        );
    }
}
