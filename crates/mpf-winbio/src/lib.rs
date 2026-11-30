//! Build-contract subset of Wine `dlls/winbio`; runtime behavior is not reimplemented.
pub const MODULE: &str = "winbio.dll";
pub const EXPORT_DECLARATIONS: usize = 74;
pub const STUB_DECLARATIONS: usize = 74;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winbio.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (74, 74, 0)
        );
    }
}
