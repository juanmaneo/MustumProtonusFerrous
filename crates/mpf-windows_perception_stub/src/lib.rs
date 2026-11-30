//! Build-contract subset of Wine `dlls/windows.perception.stub`; runtime behavior is not reimplemented.
pub const MODULE: &str = "windows.perception.stub.dll";
pub const IMPORTS: &str = "combase user32";
pub const EXPORT_DECLARATIONS: usize = 5;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 7;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.perception.stub.dll");
        assert_eq!(IMPORTS, "combase user32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (5, 2, 7)
        );
    }
}
