//! Build-contract subset of Wine `dlls/windows.security.credentials.ui.userconsentverifier`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.security.credentials.ui.userconsentverifier.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 4;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(
            MODULE,
            "windows.security.credentials.ui.userconsentverifier.dll"
        );
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 4)
        );
    }
}
