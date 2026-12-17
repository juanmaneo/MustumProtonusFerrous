//! Portable build-contract and `@ stub` payload model for Wine 11.22 `dlls/wmasf`,
//! pinned at `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//!
//! The spec's 35 names have nonalphabetical declaration-order ordinals. Shared
//! `libs/winecrt0/{dll_main.c,stub.c}` supplies Wine's default entry and raising stubs.
//! This portable crate returns records, not native ABI/SEH or loader proof; its omitted
//! runtime behavior is implemented separately in the [native runtime port](../../mpf-wmasf-runtime/PORTING.md).
//! See that document for source attribution, builds, baseline evidence and pending native pairing.
//! Neither model nor runtime implements actual ASF/media processing.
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

/// Models the payload of `__wine_spec_unimplemented_stub` in pinned `libs/winecrt0/stub.c`.
/// The shared helper loops on imported `RaiseException(0x80000100, 1, 2, args)` with
/// module/function string pointers, retrying if it returns; there is no `FIXME` logger.
/// Returning this record is a portable-model abstraction, not native ABI/SEH behavior.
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
