//! Build-contract subset of Wine's `dlls/twain_32`; no TWAIN export behavior is modeled here.
pub const MODULE: &str = "twain_32.dll";
pub const ARCHITECTURE: &str = "i386";
pub const EXPORT_DECLARATIONS: usize = 1;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "twain_32.dll");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (1, 0, 1)
        );
    }
}
