/// Windows architectures considered when checking spec availability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    Arm,
    I386,
    Win64,
}

/// One unconditional `@ stub` declaration in `dlls/wdscore/wdscore.spec`.
///
/// The spec omits explicit ordinals, so `ordinal` is its one-based declaration position, as
/// verified against the x86-64 Wine-built DLL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubExport {
    pub ordinal: u16,
    pub name: &'static str,
    /// `None` means available on all architectures; all wdscore entries are unrestricted.
    pub arch: Option<Arch>,
}

/// The `wdscore.spec` exports in declaration order. All entries are named `@ stub` exports.
pub const EXPORTS: [StubExport; 93] = [
    StubExport {
        ordinal: 1,
        name: "WdsGetPointer",
        arch: None,
    },
    StubExport {
        ordinal: 2,
        name: "ConstructPartialMsgIfA",
        arch: None,
    },
    StubExport {
        ordinal: 3,
        name: "ConstructPartialMsgIfW",
        arch: None,
    },
    StubExport {
        ordinal: 4,
        name: "ConstructPartialMsgVA",
        arch: None,
    },
    StubExport {
        ordinal: 5,
        name: "ConstructPartialMsgVW",
        arch: None,
    },
    StubExport {
        ordinal: 6,
        name: "CurrentIP",
        arch: None,
    },
    StubExport {
        ordinal: 7,
        name: "EndMajorTask",
        arch: None,
    },
    StubExport {
        ordinal: 8,
        name: "EndMinorTask",
        arch: None,
    },
    StubExport {
        ordinal: 9,
        name: "GetMajorTask",
        arch: None,
    },
    StubExport {
        ordinal: 10,
        name: "GetMajorTaskA",
        arch: None,
    },
    StubExport {
        ordinal: 11,
        name: "GetMinorTask",
        arch: None,
    },
    StubExport {
        ordinal: 12,
        name: "GetMinorTaskA",
        arch: None,
    },
    StubExport {
        ordinal: 13,
        name: "StartMajorTask",
        arch: None,
    },
    StubExport {
        ordinal: 14,
        name: "StartMinorTask",
        arch: None,
    },
    StubExport {
        ordinal: 15,
        name: "WdsAbortBlackboardItemEnum",
        arch: None,
    },
    StubExport {
        ordinal: 16,
        name: "WdsAddModule",
        arch: None,
    },
    StubExport {
        ordinal: 17,
        name: "WdsAddUsmtLogStack",
        arch: None,
    },
    StubExport {
        ordinal: 18,
        name: "WdsAllocCollection",
        arch: None,
    },
    StubExport {
        ordinal: 19,
        name: "WdsCollectionAddValue",
        arch: None,
    },
    StubExport {
        ordinal: 20,
        name: "WdsCollectionGetValue",
        arch: None,
    },
    StubExport {
        ordinal: 21,
        name: "WdsCopyBlackboardItems",
        arch: None,
    },
    StubExport {
        ordinal: 22,
        name: "WdsCopyBlackboardItemsEx",
        arch: None,
    },
    StubExport {
        ordinal: 23,
        name: "WdsCreateBlackboard",
        arch: None,
    },
    StubExport {
        ordinal: 24,
        name: "WdsDeleteBlackboardValue",
        arch: None,
    },
    StubExport {
        ordinal: 25,
        name: "WdsDeleteEvent",
        arch: None,
    },
    StubExport {
        ordinal: 26,
        name: "WdsDestroyBlackboard",
        arch: None,
    },
    StubExport {
        ordinal: 27,
        name: "WdsDuplicateData",
        arch: None,
    },
    StubExport {
        ordinal: 28,
        name: "WdsEnableDiagnosticMode",
        arch: None,
    },
    StubExport {
        ordinal: 29,
        name: "WdsEnableExit",
        arch: None,
    },
    StubExport {
        ordinal: 30,
        name: "WdsEnableExitEx",
        arch: None,
    },
    StubExport {
        ordinal: 31,
        name: "WdsEnumFirstBlackboardItem",
        arch: None,
    },
    StubExport {
        ordinal: 32,
        name: "WdsEnumFirstCollectionValue",
        arch: None,
    },
    StubExport {
        ordinal: 33,
        name: "WdsEnumNextBlackboardItem",
        arch: None,
    },
    StubExport {
        ordinal: 34,
        name: "WdsEnumNextCollectionValue",
        arch: None,
    },
    StubExport {
        ordinal: 35,
        name: "WdsExecuteWorkQueue",
        arch: None,
    },
    StubExport {
        ordinal: 36,
        name: "WdsExecuteWorkQueue2",
        arch: None,
    },
    StubExport {
        ordinal: 37,
        name: "WdsExecuteWorkQueueEx",
        arch: None,
    },
    StubExport {
        ordinal: 38,
        name: "WdsExitImmediately",
        arch: None,
    },
    StubExport {
        ordinal: 39,
        name: "WdsExitImmediatelyEx",
        arch: None,
    },
    StubExport {
        ordinal: 40,
        name: "WdsFreeCollection",
        arch: None,
    },
    StubExport {
        ordinal: 41,
        name: "WdsFreeData",
        arch: None,
    },
    StubExport {
        ordinal: 42,
        name: "WdsGenericSetupLogInit",
        arch: None,
    },
    StubExport {
        ordinal: 43,
        name: "WdsGetAssertFlags",
        arch: None,
    },
    StubExport {
        ordinal: 44,
        name: "WdsGetBlackboardBinaryData",
        arch: None,
    },
    StubExport {
        ordinal: 45,
        name: "WdsGetBlackboardStringA",
        arch: None,
    },
    StubExport {
        ordinal: 46,
        name: "WdsGetBlackboardStringW",
        arch: None,
    },
    StubExport {
        ordinal: 47,
        name: "WdsGetBlackboardUintPtr",
        arch: None,
    },
    StubExport {
        ordinal: 48,
        name: "WdsGetBlackboardValue",
        arch: None,
    },
    StubExport {
        ordinal: 49,
        name: "WdsGetCurrentExecutionGroup",
        arch: None,
    },
    StubExport {
        ordinal: 50,
        name: "WdsGetSetupLog",
        arch: None,
    },
    StubExport {
        ordinal: 51,
        name: "WdsTempDir",
        arch: None,
    },
    StubExport {
        ordinal: 52,
        name: "WdsInitialize",
        arch: None,
    },
    StubExport {
        ordinal: 53,
        name: "WdsInitializeCallbackArray",
        arch: None,
    },
    StubExport {
        ordinal: 54,
        name: "WdsInitializeDataBinary",
        arch: None,
    },
    StubExport {
        ordinal: 55,
        name: "WdsInitializeDataStringA",
        arch: None,
    },
    StubExport {
        ordinal: 56,
        name: "WdsInitializeDataStringW",
        arch: None,
    },
    StubExport {
        ordinal: 57,
        name: "WdsInitializeDataUInt32",
        arch: None,
    },
    StubExport {
        ordinal: 58,
        name: "WdsInitializeDataUInt64",
        arch: None,
    },
    StubExport {
        ordinal: 59,
        name: "WdsIsDiagnosticModeEnabled",
        arch: None,
    },
    StubExport {
        ordinal: 60,
        name: "WdsIterateOfflineQueue",
        arch: None,
    },
    StubExport {
        ordinal: 61,
        name: "WdsIterateQueue",
        arch: None,
    },
    StubExport {
        ordinal: 62,
        name: "WdsLockBlackboardValue",
        arch: None,
    },
    StubExport {
        ordinal: 63,
        name: "WdsLockExecutionGroup",
        arch: None,
    },
    StubExport {
        ordinal: 64,
        name: "WdsLogCreate",
        arch: None,
    },
    StubExport {
        ordinal: 65,
        name: "WdsLogDestroy",
        arch: None,
    },
    StubExport {
        ordinal: 66,
        name: "WdsLogRegStockProviders",
        arch: None,
    },
    StubExport {
        ordinal: 67,
        name: "WdsLogRegisterProvider",
        arch: None,
    },
    StubExport {
        ordinal: 68,
        name: "WdsLogStructuredException",
        arch: None,
    },
    StubExport {
        ordinal: 69,
        name: "WdsLogUnRegStockProviders",
        arch: None,
    },
    StubExport {
        ordinal: 70,
        name: "WdsLogUnRegisterProvider",
        arch: None,
    },
    StubExport {
        ordinal: 71,
        name: "WdsPackCollection",
        arch: None,
    },
    StubExport {
        ordinal: 72,
        name: "WdsPublish",
        arch: None,
    },
    StubExport {
        ordinal: 73,
        name: "WdsPublishEx",
        arch: None,
    },
    StubExport {
        ordinal: 74,
        name: "WdsPublishImmediateAsynch",
        arch: None,
    },
    StubExport {
        ordinal: 75,
        name: "WdsPublishImmediateEx",
        arch: None,
    },
    StubExport {
        ordinal: 76,
        name: "WdsPublishOffline",
        arch: None,
    },
    StubExport {
        ordinal: 77,
        name: "WdsSeqAlloc",
        arch: None,
    },
    StubExport {
        ordinal: 78,
        name: "WdsSeqFree",
        arch: None,
    },
    StubExport {
        ordinal: 79,
        name: "WdsSetAssertFlags",
        arch: None,
    },
    StubExport {
        ordinal: 80,
        name: "WdsSetBlackboardValue",
        arch: None,
    },
    StubExport {
        ordinal: 81,
        name: "WdsSetNextExecutionGroup",
        arch: None,
    },
    StubExport {
        ordinal: 82,
        name: "WdsSetUILanguage",
        arch: None,
    },
    StubExport {
        ordinal: 83,
        name: "WdsSetupLogDestroy",
        arch: None,
    },
    StubExport {
        ordinal: 84,
        name: "WdsSetupLogInit",
        arch: None,
    },
    StubExport {
        ordinal: 85,
        name: "WdsSetLogMessageA",
        arch: None,
    },
    StubExport {
        ordinal: 86,
        name: "WdsSetLogMessageW",
        arch: None,
    },
    StubExport {
        ordinal: 87,
        name: "WdsSubscribeEx",
        arch: None,
    },
    StubExport {
        ordinal: 88,
        name: "WdsTerminate",
        arch: None,
    },
    StubExport {
        ordinal: 89,
        name: "WdsUnlockExecutionGroup",
        arch: None,
    },
    StubExport {
        ordinal: 90,
        name: "WdsUnpackCollection",
        arch: None,
    },
    StubExport {
        ordinal: 91,
        name: "WdsUnsubscribe",
        arch: None,
    },
    StubExport {
        ordinal: 92,
        name: "WdsUnsubscribeEx",
        arch: None,
    },
    StubExport {
        ordinal: 93,
        name: "WdsValidBlackboard",
        arch: None,
    },
];

/// Finds an export by its exact, case-sensitive name.
pub fn find_export(name: &str) -> Option<StubExport> {
    EXPORTS.iter().find(|export| export.name == name).copied()
}

/// Finds an export by ordinal.
pub fn find_export_by_ordinal(ordinal: u16) -> Option<StubExport> {
    EXPORTS
        .iter()
        .find(|export| export.ordinal == ordinal)
        .copied()
}

/// Finds an export by name when it is available on `target_arch`.
pub fn find_export_for_arch(name: &str, target_arch: Arch) -> Option<StubExport> {
    find_export(name).filter(|export| export.arch.is_none() || export.arch == Some(target_arch))
}
