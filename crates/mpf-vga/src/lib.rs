//! Build-contract subset of Wine `dlls/vga`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vga.dll";
pub const EXPORT_DECLARATIONS: usize = 0;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vga.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (0, 0, 0)
        );
    }
}
