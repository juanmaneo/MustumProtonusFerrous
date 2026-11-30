//! Build-contract subset of Wine `dlls/windows.networking.connectivity`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.networking.connectivity.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 10;
pub const STUB_DECLARATIONS: usize = 5;
pub const BUILD_INPUTS: usize = 3;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.networking.connectivity.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (10, 5, 3)
        );
    }
}
