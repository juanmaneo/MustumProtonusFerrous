//! Build-contract subset of Wine's `dlls/ndis.sys`.
//!
//! The implementation and spec contain many NDIS entry points; this crate
//! records their module/build inventory but does not emulate the driver API.

pub const MODULE: &str = "ndis.sys";
pub const IMPORTS: &str = "advapi32 ntoskrnl iphlpapi";
pub const SPEC_EXPORT_DECLARATIONS: usize = 276;
pub const SPEC_STUB_DECLARATIONS: usize = 271;
pub const SOURCE_FILES: usize = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_driver_build_and_spec_contract() {
        assert_eq!(MODULE, "ndis.sys");
        assert_eq!(IMPORTS, "advapi32 ntoskrnl iphlpapi");
        assert_eq!(SPEC_EXPORT_DECLARATIONS, 276);
        assert_eq!(SPEC_STUB_DECLARATIONS, 271);
        assert_eq!(SOURCE_FILES, 2);
    }
}
