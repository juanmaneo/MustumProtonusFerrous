//! Build-contract subset of Wine 11.22's `dlls/utildll`, pinned at
//! `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`; all 36 declared exports are stubs.
//!
//! `dlls/utildll/{Makefile.in,utildll.spec}` defines the inventory and prefer-native
//! flag; shared `libs/winecrt0/{dll_main.c,stub.c}` supplies the default BOOL entry
//! and imported `RaiseException` retry loop, not `RtlRaiseException` or a logger.
//! These export constants are not native ABI, entry, SEH or loader proof. See the
//! [native runtime port](../../mpf-utildll-runtime/PORTING.md) for implementation,
//! source attribution, build commands and validation scope.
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
