//! Build-contract subset of Wine `dlls/winsqlite3`; runtime behavior is not reimplemented.
pub const MODULE: &str = "winsqlite3.dll";
pub const IMPORTS: &str = "$(SQLITE3_PE_LIBS)";
pub const EXPORT_DECLARATIONS: usize = 296;
pub const STUB_DECLARATIONS: usize = 2;
pub const BUILD_INPUTS: usize = 0;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "winsqlite3.dll");
        assert_eq!(IMPORTS, "$(SQLITE3_PE_LIBS)");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (296, 2, 0)
        );
    }
}
