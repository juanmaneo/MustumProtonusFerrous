//! Build-contract subset of Wine `dlls/windows.storage`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.storage.dll";
pub const IMPORTS: &str = "shell32 combase";
pub const EXPORT_DECLARATIONS: usize = 323;
pub const STUB_DECLARATIONS: usize = 235;
pub const BUILD_INPUTS: usize = 5;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.storage.dll");
        assert_eq!(IMPORTS, "shell32 combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (323, 235, 5)
        );
    }
}
