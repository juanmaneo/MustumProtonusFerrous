//! Build-contract subset of Wine's `dlls/user.exe16`; the Win16 USER API is not reimplemented here.
pub const MODULE: &str = "user.exe16";
pub const ARCHITECTURE: &str = "$(WIN16_ARCH)";
pub const IMPORTS: &str = "mpr user32 gdi32 win32u";
pub const EXPORT_DECLARATIONS: usize = 539;
pub const STUB_DECLARATIONS: usize = 78;
pub const BUILD_INPUTS: usize = 8;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (1, 0, 0, 0);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "user.exe16");
        assert_eq!(ARCHITECTURE, "$(WIN16_ARCH)");
        assert_eq!(IMPORTS, "mpr user32 gdi32 win32u");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (539, 78, 8)
        );
        assert_eq!(PRODUCT_VERSION, (1, 0, 0, 0));
    }
}
