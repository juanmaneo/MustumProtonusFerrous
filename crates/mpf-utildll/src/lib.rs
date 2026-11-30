//! Build-contract subset of Wine's `dlls/utildll`; all 36 declared exports are stubs.
pub const MODULE: &str = "utildll.dll";
pub const EXPORT_DECLARATIONS: usize = 36;
pub const STUB_DECLARATIONS: usize = 36;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "utildll.dll");
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (36, 36));
    }
}
