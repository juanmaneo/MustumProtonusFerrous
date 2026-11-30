//! Build-contract subset of Wine `dlls/winewayland.drv`; runtime behavior is not reimplemented.
pub const MODULE: &str = "winewayland.drv";
pub const IMPORTS: &str = "user32 win32u";
pub const EXPORT_DECLARATIONS: usize = 0;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 27;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winewayland.drv");
        assert_eq!(IMPORTS, "user32 win32u");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (0, 0, 27)
        );
    }
}
