//! Build-contract subset of Wine `dlls/windows.gaming.ui.gamebar`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.gaming.ui.gamebar.dll";
pub const IMPORTS: &str = "combase uuid";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.gaming.ui.gamebar.dll");
        assert_eq!(IMPORTS, "combase uuid");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
