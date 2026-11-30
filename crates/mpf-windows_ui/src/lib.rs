//! Build-contract subset of Wine `dlls/windows.ui`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.ui.dll";
pub const IMPORTS: &str = "combase advapi32 user32";
pub const EXPORT_DECLARATIONS: usize = 7;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 8;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.ui.dll");
        assert_eq!(IMPORTS, "combase advapi32 user32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (7, 2, 8)
        );
    }
}
