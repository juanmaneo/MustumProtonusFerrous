//! Build-contract subset of Wine `dlls/wminet_utils`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wminet_utils.dll";
pub const IMPORTS: &str = "ole32";
pub const EXPORT_DECLARATIONS: usize = 65;
pub const STUB_DECLARATIONS: usize = 44;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wminet_utils.dll");
        assert_eq!(IMPORTS, "ole32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (65, 44, 1)
        );
    }
}
