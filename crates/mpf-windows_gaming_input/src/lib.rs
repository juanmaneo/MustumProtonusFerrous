//! Build-contract subset of Wine `dlls/windows.gaming.input`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.gaming.input.dll";
pub const IMPORTS: &str = "combase uuid user32 dinput8 setupapi hid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 17;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.gaming.input.dll");
        assert_eq!(IMPORTS, "combase uuid user32 dinput8 setupapi hid");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 17)
        );
    }
}
