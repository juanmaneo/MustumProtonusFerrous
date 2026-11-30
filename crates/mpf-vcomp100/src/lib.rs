//! Build-contract subset of Wine's `dlls/vcomp100`; OpenMP runtime behavior is not reimplemented.
pub const MODULE: &str = "vcomp100.dll";
pub const EXPORT_DECLARATIONS: usize = 112;
pub const STUB_DECLARATIONS: usize = 8;
pub const BUILD_INPUTS: usize = 2;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vcomp100.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (112, 8, 2)
        );
    }
}
