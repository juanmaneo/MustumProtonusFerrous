//! Build-contract subset of Wine `dlls/windows.devices.bluetooth`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.devices.bluetooth.dll";
pub const IMPORTS: &str = "bluetoothapis combase setupapi";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 9;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.devices.bluetooth.dll");
        assert_eq!(IMPORTS, "bluetoothapis combase setupapi");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 9)
        );
    }
}
