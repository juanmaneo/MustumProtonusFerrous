//! Build-contract subset of Wine `dlls/windows.applicationmodel`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.applicationmodel.dll";
pub const IMPORTS: &str = "combase kernelbase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 4;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.applicationmodel.dll");
        assert_eq!(IMPORTS, "combase kernelbase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 4)
        );
    }
}
