//! Results from calling every named export with the supplied Wine `stubprobe.exe`.
//!
//! The 93 exports were probed sequentially in six batches of at most 16. Every row had code
//! `0x80000100`, flags `0x1`, two exception parameters, module `wdscore.dll`, and the matching
//! function name. This test pins both the probe's complete name coverage and the observed record.

use super::*;

const ORACLE_EXPORT_NAMES: [&str; 93] = [
    "WdsGetPointer",
    "ConstructPartialMsgIfA",
    "ConstructPartialMsgIfW",
    "ConstructPartialMsgVA",
    "ConstructPartialMsgVW",
    "CurrentIP",
    "EndMajorTask",
    "EndMinorTask",
    "GetMajorTask",
    "GetMajorTaskA",
    "GetMinorTask",
    "GetMinorTaskA",
    "StartMajorTask",
    "StartMinorTask",
    "WdsAbortBlackboardItemEnum",
    "WdsAddModule",
    "WdsAddUsmtLogStack",
    "WdsAllocCollection",
    "WdsCollectionAddValue",
    "WdsCollectionGetValue",
    "WdsCopyBlackboardItems",
    "WdsCopyBlackboardItemsEx",
    "WdsCreateBlackboard",
    "WdsDeleteBlackboardValue",
    "WdsDeleteEvent",
    "WdsDestroyBlackboard",
    "WdsDuplicateData",
    "WdsEnableDiagnosticMode",
    "WdsEnableExit",
    "WdsEnableExitEx",
    "WdsEnumFirstBlackboardItem",
    "WdsEnumFirstCollectionValue",
    "WdsEnumNextBlackboardItem",
    "WdsEnumNextCollectionValue",
    "WdsExecuteWorkQueue",
    "WdsExecuteWorkQueue2",
    "WdsExecuteWorkQueueEx",
    "WdsExitImmediately",
    "WdsExitImmediatelyEx",
    "WdsFreeCollection",
    "WdsFreeData",
    "WdsGenericSetupLogInit",
    "WdsGetAssertFlags",
    "WdsGetBlackboardBinaryData",
    "WdsGetBlackboardStringA",
    "WdsGetBlackboardStringW",
    "WdsGetBlackboardUintPtr",
    "WdsGetBlackboardValue",
    "WdsGetCurrentExecutionGroup",
    "WdsGetSetupLog",
    "WdsTempDir",
    "WdsInitialize",
    "WdsInitializeCallbackArray",
    "WdsInitializeDataBinary",
    "WdsInitializeDataStringA",
    "WdsInitializeDataStringW",
    "WdsInitializeDataUInt32",
    "WdsInitializeDataUInt64",
    "WdsIsDiagnosticModeEnabled",
    "WdsIterateOfflineQueue",
    "WdsIterateQueue",
    "WdsLockBlackboardValue",
    "WdsLockExecutionGroup",
    "WdsLogCreate",
    "WdsLogDestroy",
    "WdsLogRegStockProviders",
    "WdsLogRegisterProvider",
    "WdsLogStructuredException",
    "WdsLogUnRegStockProviders",
    "WdsLogUnRegisterProvider",
    "WdsPackCollection",
    "WdsPublish",
    "WdsPublishEx",
    "WdsPublishImmediateAsynch",
    "WdsPublishImmediateEx",
    "WdsPublishOffline",
    "WdsSeqAlloc",
    "WdsSeqFree",
    "WdsSetAssertFlags",
    "WdsSetBlackboardValue",
    "WdsSetNextExecutionGroup",
    "WdsSetUILanguage",
    "WdsSetupLogDestroy",
    "WdsSetupLogInit",
    "WdsSetLogMessageA",
    "WdsSetLogMessageW",
    "WdsSubscribeEx",
    "WdsTerminate",
    "WdsUnlockExecutionGroup",
    "WdsUnpackCollection",
    "WdsUnsubscribe",
    "WdsUnsubscribeEx",
    "WdsValidBlackboard",
];

#[test]
fn every_oracle_named_export_raises_the_observed_wine_stub_exception() {
    assert_eq!(ORACLE_EXPORT_NAMES.len(), EXPORTS.len());

    for (index, (oracle_name, export)) in ORACLE_EXPORT_NAMES.iter().zip(EXPORTS).enumerate() {
        assert_eq!(*oracle_name, export.name, "export index {index}");
        assert_eq!(export.ordinal, u16::try_from(index + 1).unwrap());
        assert_eq!(
            dispatch_export(oracle_name, Arch::Win64),
            Ok(StubException {
                code: 0x8000_0100,
                flags: 0x1,
                number_parameters: 2,
                module: "wdscore.dll",
                function: oracle_name,
            }),
            "oracle export {oracle_name}"
        );
    }
}
