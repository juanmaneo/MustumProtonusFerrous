//! Build-contract subset of Wine `dlls/windows.devices.enumeration`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.devices.enumeration.dll";
pub const IMPORTS: &str = "cfgmgr32 combase propsys uuid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 11;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.devices.enumeration.dll");
        assert_eq!(IMPORTS, "cfgmgr32 combase propsys uuid");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 11)
        );
    }
}
