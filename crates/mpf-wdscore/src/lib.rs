//! Build-contract subset of Wine `dlls/wdscore`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wdscore.dll";
pub const EXPORT_DECLARATIONS: usize = 93;
pub const STUB_DECLARATIONS: usize = 93;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wdscore.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (93, 93, 0)
        );
    }
}
