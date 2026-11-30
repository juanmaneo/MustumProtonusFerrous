//! Build-contract subset of Wine `dlls/wineps.drv`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wineps.drv";
pub const IMPORTS: &str = "user32 gdi32 advapi32 win32u";
pub const EXPORT_DECLARATIONS: usize = 9;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 29;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wineps.drv");
        assert_eq!(IMPORTS, "user32 gdi32 advapi32 win32u");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (9, 0, 29)
        );
    }
}
