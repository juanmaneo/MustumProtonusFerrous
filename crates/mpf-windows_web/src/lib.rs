//! Build-contract subset of Wine `dlls/windows.web`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.web.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 6;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 5;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.web.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (6, 0, 5)
        );
    }
}
