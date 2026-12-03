//! Build-contract subset of Wine's `dlls/strmdll`; all five spec declarations are stubs.
pub const MODULE: &str = "strmdll.dll";
pub const EXPORTS: [&str; 5] = [
    "CreateAsfFormatSet",
    "NSSecurityLibraryInit",
    "SelectCrabis",
    "SelectHelper",
    "SelectMediaStream",
];
pub const EXPORT_DECLARATIONS: usize = 5;
pub const STUB_DECLARATIONS: usize = 5;
pub const PRODUCT_VERSION: (u16, u16, u16, u16) = (4, 1, 0, 3936);

pub const WINE_STUB_EXCEPTION_CODE: u32 = 0x8000_0100;
pub const WINE_STUB_EXCEPTION_FLAGS: u32 = 1;
pub const WINE_STUB_EXCEPTION_PARAMETER_COUNT: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub parameter_count: u32,
    pub module: &'static str,
    pub function: &'a str,
}

pub fn expected_stub_exception(function: &str) -> Option<StubException<'_>> {
    if !EXPORTS.contains(&function) {
        return None;
    }

    Some(StubException {
        code: WINE_STUB_EXCEPTION_CODE,
        flags: WINE_STUB_EXCEPTION_FLAGS,
        parameter_count: WINE_STUB_EXCEPTION_PARAMETER_COUNT,
        module: MODULE,
        function,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "strmdll.dll");
        assert_eq!(
            EXPORTS,
            [
                "CreateAsfFormatSet",
                "NSSecurityLibraryInit",
                "SelectCrabis",
                "SelectHelper",
                "SelectMediaStream",
            ]
        );
        assert_eq!(EXPORTS.len(), EXPORT_DECLARATIONS);
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (5, 5));
        assert_eq!(PRODUCT_VERSION, (4, 1, 0, 3936));
    }
}
