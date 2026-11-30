//! Build-contract subset of Wine's `dlls/unicows`; export forwarding behavior is not reimplemented.
pub const MODULE: &str = "unicows.dll";
pub const ARCHITECTURE: &str = "i386";
pub const EXPORT_DECLARATIONS: usize = 507;
pub const STUB_DECLARATIONS: usize = 3;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "unicows.dll");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (507, 3));
    }
}
