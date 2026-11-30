//! Build-contract subset of Wine `dlls/windows.media.mediacontrol`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.media.mediacontrol.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 11;
pub const STUB_DECLARATIONS: usize = 8;
pub const BUILD_INPUTS: usize = 2;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.media.mediacontrol.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (11, 8, 2)
        );
    }
}
