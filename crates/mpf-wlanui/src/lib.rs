//! Build-contract subset of Wine `dlls/wlanui`; runtime behavior is not reimplemented.
pub const MODULE: &str = "wlanui.dll";
pub const EXPORT_DECLARATIONS: usize = 6;
pub const STUB_DECLARATIONS: usize = 6;
pub const BUILD_INPUTS: usize = 0;

/// The `@ stub` exports in `wlanui.spec`, in spec order.
pub const EXPORTS: [&str; 6] = [
    "DllGetClassObject",
    "WLFreeProfile",
    "WLFreeProfileXml",
    "WLInvokeProfileUI",
    "WLInvokeProfileUIFromXMLFile",
    "WlanUIEditProfile",
];

/// `EXCEPTION_WINE_STUB` from `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The exception record raised by a `@ stub` export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'a str,
}

/// Models the exception raised by a named `wlanui.dll` stub export.
///
/// Returns `None` for names that are not in the spec export table.
pub fn export_stub(name: &str) -> Option<StubException<'_>> {
    if EXPORTS.contains(&name) {
        Some(StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: MODULE,
            function: name,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wlanui.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (6, 6, 0)
        );
        assert_eq!(EXPORTS.len(), EXPORT_DECLARATIONS);
    }

    #[test]
    fn spec_exports_are_stubbed_by_the_model() {
        for name in EXPORTS {
            assert_eq!(
                export_stub(name),
                Some(StubException {
                    code: EXCEPTION_WINE_STUB,
                    flags: EXCEPTION_NONCONTINUABLE,
                    number_parameters: 2,
                    module: MODULE,
                    function: name,
                })
            );
        }
        assert_eq!(export_stub("NotAnExport"), None);
    }
}
