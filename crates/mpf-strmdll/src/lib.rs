//! Build-contract subset of Wine's `dlls/strmdll`; all five spec declarations are stubs.
pub const MODULE: &str = "strmdll.dll";
pub const EXPORT_DECLARATIONS: usize = 5;
pub const STUB_DECLARATIONS: usize = 5;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (4, 1, 0, 3936);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "strmdll.dll");
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (5, 5));
        assert_eq!(PRODUCT_VERSION, (4, 1, 0, 3936));
    }
}
