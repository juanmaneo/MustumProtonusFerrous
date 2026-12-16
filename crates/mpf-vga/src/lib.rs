//! Build contract for Wine `dlls/vga`, a data-only native-subsystem image.
//! The source-owned version resource, loadable x86/x64 artifacts and live oracle
//! are in `mpf-vga-runtime`; `cargo xtask vga-dll` builds the native image.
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
