//! Build-contract subset of Wine `dlls/wmi`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wmi.dll";
pub const IMPORTS: &str = "advapi32";
pub const EXPORT_DECLARATIONS: usize = 45;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wmi.dll");
        assert_eq!(IMPORTS, "advapi32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (45, 0, 1)
        );
    }
}
