//! Build-contract subset of Wine's `dlls/utildll`; all 36 declared exports are stubs.
pub const MODULE: &str = "utildll.dll";

/// Named exports from `dlls/utildll/utildll.spec`, in ordinal order.
pub const NAMED_EXPORTS: &[&str] = &[
    "AsyncDeviceEnumerate",
    "CachedGetUserFromSid",
    "CalculateDiffTime",
    "CalculateElapsedTime",
    "CompareElapsedTime",
    "ConfigureModem",
    "CtxGetAnyDCName",
    "CurrentDateTimeString",
    "DateTimeString",
    "ElapsedTimeString",
    "EnumerateMultiUserServers",
    "FormDecoratedAsyncDeviceName",
    "GetAssociatedPortName",
    "GetSystemMessageA",
    "GetSystemMessageW",
    "GetUnknownString",
    "GetUserFromSid",
    "HaveAnonymousUsersChanged",
    "InitializeAnonymousUserCompareList",
    "InstallModem",
    "IsPartOfDomain",
    "NetBIOSDeviceEnumerate",
    "NetworkDeviceEnumerate",
    "ParseDecoratedAsyncDeviceName",
    "QueryCurrentWinStation",
    "RegGetNetworkDeviceName",
    "RegGetNetworkServiceName",
    "SetupAsyncCdConfig",
    "StandardErrorMessage",
    "StrAsyncConnectState",
    "StrConnectState",
    "StrProcessState",
    "StrSdClass",
    "StrSystemWaitReason",
    "TestUserForAdmin",
    "WinEnumerateDevices",
];

pub const EXPORT_DECLARATIONS: usize = 36;
pub const STUB_DECLARATIONS: usize = 36;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "utildll.dll");
        assert_eq!(NAMED_EXPORTS.len(), EXPORT_DECLARATIONS);
        assert_eq!(NAMED_EXPORTS.len(), STUB_DECLARATIONS);
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (36, 36));
    }
}
