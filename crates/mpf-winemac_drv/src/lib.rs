//! Build-contract subset of Wine `dlls/winemac.drv`; runtime behavior is not reimplemented.
pub const MODULE: &str = "winemac.drv";
pub const IMPORTS: &str = "uuid rpcrt4 user32 gdi32 win32u";
pub const EXPORT_DECLARATIONS: usize = 0;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 25;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winemac.drv");
        assert_eq!(IMPORTS, "uuid rpcrt4 user32 gdi32 win32u");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (0, 0, 25)
        );
    }
}
