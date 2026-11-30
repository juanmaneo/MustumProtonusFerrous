//! Build-contract subset of Wine `dlls/windows.networking.hostname`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.networking.hostname.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 12;
pub const STUB_DECLARATIONS: usize = 6;
pub const BUILD_INPUTS: usize = 3;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.networking.hostname.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (12, 6, 3)
        );
    }
}
