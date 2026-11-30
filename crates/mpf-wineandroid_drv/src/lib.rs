//! Build-contract subset of Wine `dlls/wineandroid.drv`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wineandroid.drv";
pub const IMPORTS: &str = "ntoskrnl";
pub const EXPORT_DECLARATIONS: usize = 0;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 8;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wineandroid.drv");
        assert_eq!(IMPORTS, "ntoskrnl");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (0, 0, 8)
        );
    }
}
