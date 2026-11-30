//! Build-contract subset of Wine `dlls/windows.networking`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.networking.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 8;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.networking.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (8, 2, 1)
        );
    }
}
