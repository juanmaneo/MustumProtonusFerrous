//! Build-contract subset of Wine `dlls/windows.storage.applicationdata`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.storage.applicationdata.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 4;
pub const STUB_DECLARATIONS: usize = 1;
pub const BUILD_INPUTS: usize = 3;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.storage.applicationdata.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (4, 1, 3)
        );
    }
}
