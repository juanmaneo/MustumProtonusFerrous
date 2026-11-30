//! Build-contract subset of Wine `dlls/windows.system.profile.systemmanufacturers`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.system.profile.systemmanufacturers.dll";
pub const IMPORTS: &str = "combase oleaut32";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.system.profile.systemmanufacturers.dll");
        assert_eq!(IMPORTS, "combase oleaut32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
