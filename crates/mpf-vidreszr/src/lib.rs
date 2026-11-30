//! Build-contract subset of Wine `dlls/vidreszr`; runtime behavior is not reimplemented.
pub const MODULE: &str = "vidreszr.dll";
pub const IMPORTS: &str =
    "$(FFMPEG_PE_LIBS) combase mfplat msdmo mfuuid dmoguids strmiids wmcodecdspuuid uuid";
pub const EXPORT_DECLARATIONS: usize = 4;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 3;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "vidreszr.dll");
        assert_eq!(
            IMPORTS,
            "$(FFMPEG_PE_LIBS) combase mfplat msdmo mfuuid dmoguids strmiids wmcodecdspuuid uuid"
        );
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (4, 0, 3)
        );
    }
}
