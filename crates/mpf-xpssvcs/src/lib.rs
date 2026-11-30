//! Build-contract subset of Wine `dlls/xpssvcs`; runtime behavior is not reimplemented.
pub const MODULE: &str = "xpssvcs.dll";
pub const EXPORT_DECLARATIONS: usize = 9;
pub const STUB_DECLARATIONS: usize = 9;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "xpssvcs.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (9, 9, 0)
        );
    }
}
