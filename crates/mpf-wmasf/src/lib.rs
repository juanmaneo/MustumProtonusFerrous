//! Build-contract subset of Wine `dlls/wmasf`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wmasf.dll";
pub const EXPORT_DECLARATIONS: usize = 35;
pub const STUB_DECLARATIONS: usize = 35;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wmasf.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (35, 35, 0)
        );
    }
}
