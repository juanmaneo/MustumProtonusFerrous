//! Build-contract subset and `@ stub` record model for Wine `dlls/wmasf`.
//!
//! Runtime export behavior is not reimplemented.
pub const MODULE: &str = "wmasf.dll";
pub const EXPORT_DECLARATIONS: usize = 35;
pub const STUB_DECLARATIONS: usize = 35;
pub const BUILD_INPUTS: usize = 0;

/// The named `@ stub` exports from `dlls/wmasf/wmasf.spec`, in declaration order.
pub const STUB_EXPORTS: [&str; 35] = [
    "ASFCreateLibrary",
    "ASFGetHeaderObject",
    "ASFGetRootObject",
    "ASFGetStreamPropertiesObject",
    "ASFFindHeaderObject",
    "ASFFindRootObject",
    "ASFFindStreamPropertiesObject",
    "CreateAsfCellPoolAllocator",
    "ASFCreateIndexMaker",
    "ASFCreateIndexMakerFileSink",
    "ASFAddPresDelta",
    "ASFAddSendDelta",
    "ASFGUIDFromCodecID",
    "ASFGUIDToCodecID",
    "ASFReadHeaderFromFile",
    "ASFCalculatePresDelta",
    "ASFCreateBitrateTracker",
    "ASFWriteHeaderToFile",
    "ASFCreateIOMonitor",
    "ASFGetDataUnitInfo",
    "ASFCreateMediaObjectIndexMaker",
    "ASFCreateStreamSelector",
    "ASFGetTimeBase",
    "ASFPresDeltaTimeToTime",
    "ASFPresDeltaToFull",
    "ASFPresFullToDelta",
    "ASFPresTimeToSendTime",
    "ASFPresTimeToTime",
    "ASFReadHeaderFromFileHandle",
    "ASFSendTimeToPresTime",
    "ASFSendTimeToTime",
    "ASFSetDataUnitInfo",
    "ASFTimeToPresDeltaTime",
    "ASFTimeToPresTime",
    "ASFTimeToSendTime",
];

/// `EXCEPTION_WINE_STUB`, raised for a Wine `@ stub` export.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE`, set on the Wine stub exception.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// The exception record raised by Wine's `__wine_spec_unimplemented_stub`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'a str,
    pub function: &'a str,
}

/// Models the exception record raised by Wine's generic unimplemented-export stub.
#[must_use]
pub fn wine_spec_unimplemented_stub<'a>(module: &'a str, function: &'a str) -> StubException<'a> {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

/// Resolves a named `wmasf.dll` stub export to its modeled Wine exception record.
#[must_use]
pub fn export_stub(function: &str) -> Option<StubException<'_>> {
    if !STUB_EXPORTS.contains(&function) {
        return None;
    }

    Some(wine_spec_unimplemented_stub(MODULE, function))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "wmasf.dll");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (35, 35, 0)
        );
    }

    #[test]
    fn spec_stubs_resolve_to_wine_stub_records() {
        assert_eq!(STUB_EXPORTS.len(), EXPORT_DECLARATIONS);
        assert_eq!(STUB_EXPORTS.len(), STUB_DECLARATIONS);

        for (index, name) in STUB_EXPORTS.iter().enumerate() {
            assert!(!STUB_EXPORTS[..index].contains(name), "duplicate {name}");
            assert_eq!(
                export_stub(name),
                Some(wine_spec_unimplemented_stub(MODULE, name)),
                "export {name}"
            );
        }
        assert_eq!(export_stub("NotAWmasfExport"), None);
    }
}
