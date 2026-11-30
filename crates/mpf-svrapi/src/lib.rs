//! Build-contract subset of Wine's `dlls/svrapi`; all declared exports are stubs.
pub const MODULE: &str = "svrapi.dll";
pub const EXPORT_DECLARATIONS: usize = 20;
pub const STUB_DECLARATIONS: usize = 20;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "svrapi.dll");
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (20, 20));
    }
}
