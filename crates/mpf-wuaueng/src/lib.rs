//! Build-contract subset of Wine `dlls/wuaueng`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wuaueng.dll";
pub const EXPORT_DECLARATIONS: usize = 15;
pub const STUB_DECLARATIONS: usize = 12;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wuaueng.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (15, 12, 0)
        );
    }
}
