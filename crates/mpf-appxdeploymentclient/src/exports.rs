//! The export table of Wine's `dlls/appxdeploymentclient/appxdeploymentclient.spec`.
//!
//! The 79 `stub` entries have no body in the Wine source. A stub entry calls `__wine_spec_unimplemented_stub`,
//! which raises `EXCEPTION_WINE_STUB` in a loop and never returns. `Export::stub_exception` reports that code.
//! The three `stdcall` entries are the real exports, implemented by `main.c` and `libs/winecrt0`.

/// `EXCEPTION_WINE_STUB` from `include/winternl.h`: raised when an unimplemented stub entry is called.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// How the spec file declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `stub`: calling the entry raises `EXCEPTION_WINE_STUB` and does not return.
    Stub,
    /// `stdcall` with `params` parameters in the spec signature.
    Stdcall { params: u8 },
}

/// One entry of the spec file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// Explicit ordinals are kept. Other entries take the lowest free ordinal from the smallest explicit one.
    pub ordinal: u16,
    /// `None` for a nameless `@` entry.
    pub name: Option<&'static str>,
    pub kind: ExportKind,
    /// `-private`: the import library does not export the entry.
    pub private: bool,
}

impl Export {
    /// The exception code that calling this entry raises, or `None` for a real export. The code is reported
    /// rather than raised, because the model cannot return from a raise.
    pub fn stub_exception(&self) -> Option<u32> {
        match self.kind {
            ExportKind::Stub => Some(EXCEPTION_WINE_STUB),
            ExportKind::Stdcall { .. } => None,
        }
    }
}

// Macros rather than `const fn`: a `const fn` is only evaluated at compile time here, so it would never run
// in a test and would appear uncovered.
macro_rules! stub {
    ($ordinal:expr, $name:expr $(,)?) => {
        Export {
            ordinal: $ordinal,
            name: $name,
            kind: ExportKind::Stub,
            private: false,
        }
    };
}

macro_rules! private_stdcall {
    ($ordinal:expr, $name:expr, $params:expr $(,)?) => {
        Export {
            ordinal: $ordinal,
            name: Some($name),
            kind: ExportKind::Stdcall { params: $params },
            private: true,
        }
    };
}

/// Every entry of the spec file, in spec order.
pub const EXPORTS: &[Export] = &[
    stub!(1, None),
    stub!(2, Some("GetApplicability")),
    stub!(3, Some("AppxCreateSharedLocalFolder")),
    stub!(4, Some("AppxPackageRepositoryRecoverStagedPackages")),
    stub!(5, Some("AppxPackageRepositoryRecoverUserInstalls")),
    stub!(6, Some("AppxRecoverUserInstallsForUpgrade")),
    stub!(7, Some("AppxDeletePackageFiles")),
    stub!(8, Some("AppxRequestRemovePackageForUser")),
    stub!(9, Some("IsPackageInstalled")),
    stub!(10, Some("RDSRecoverRequests")),
    stub!(11, Some("AppxPreStageCleanupRunTask")),
    stub!(12, Some("AppxPreRegisterPackage")),
    stub!(13, Some("ReArmAppxPreStageCleanupTask")),
    stub!(14, Some("AppxAddPackageToAllUserStoreForPbr")),
    stub!(15, Some("GetPackageApplicabilityForUserLogon")),
    stub!(16, None),
    stub!(17, Some("AppxStagePackage")),
    stub!(18, Some("AppxGetPackageInstalledLocation")),
    stub!(19, Some("AppxDestagePackage")),
    stub!(20, Some("GetApplicability2")),
    stub!(21, Some("AppxGetStagedPackageFullNameFromFamilyName")),
    stub!(22, Some("AppxIsStagedPackageStoreSigned")),
    stub!(23, Some("RegisterNotification")),
    stub!(24, Some("UnregisterNotification")),
    stub!(25, Some("GetNotificationPayload")),
    stub!(26, Some("NotifyPackageStatusChanged")),
    stub!(27, Some("VerifyPackage")),
    stub!(28, Some("AppxPreRegisterAllInboxPackages")),
    stub!(29, Some("AppxValidatePackagesWithOptions")),
    stub!(30, Some("AppxRemovePackageForAllUsers")),
    stub!(31, Some("RequestContentGroups")),
    stub!(32, Some("GetApplicability4")),
    stub!(33, Some("RequestContentGroupsForFullTrust")),
    stub!(34, Some("GeneratePreInstalledPriFiles")),
    stub!(35, Some("PopulateProtocolAndFTA")),
    stub!(36, Some("FixJunctionsForAppsIfNecessary")),
    stub!(37, Some("AppxRemovePackageForUserSid")),
    stub!(38, Some("CreateCanonicalPriFile")),
    stub!(39, Some("RegisterNotificationForUser")),
    stub!(40, Some("UnregisterNotificationForUser")),
    stub!(41, Some("GetNotificationPayloadForUser")),
    stub!(42, Some("AppxCleanupWCIReparsePoints")),
    stub!(43, Some("RepairPackageFileAcls")),
    stub!(44, Some("EnsurePackageFamilyIsRegisteredBeforeActivation")),
    stub!(45, Some("AppxCleanupSystemAppsMigratedToFOD")),
    stub!(46, Some("AppxCleanupOrphanPackages")),
    stub!(47, Some("CheckComCallerHasCapabilities")),
    stub!(48, Some("GetBundleApplicablePackages")),
    stub!(49, Some("GetApplicability5")),
    stub!(50, Some("DeleteApplicabilityInfoArray")),
    stub!(51, Some("UpdateAgentCreateDownload")),
    stub!(52, Some("UpdateAgentGetDownloadRanges")),
    stub!(53, Some("UpdateAgentCancelAllDownloads")),
    stub!(54, Some("UpdateDataSourceRegister")),
    stub!(55, Some("UpdateDataSourceAddRange")),
    stub!(56, Some("UpdateDataSourceRun")),
    stub!(57, Some("UpdateDataSourceCancelRun")),
    stub!(58, Some("GetPackageRegistrationStatusForUser")),
    stub!(59, Some("IsSharedAppsEnabled")),
    stub!(60, Some("AppInstallerUpdateAllTask")),
    stub!(61, Some("CheckAppInstallerUpdateAvailability")),
    stub!(62, Some("UpdateAgentFreeDownloadRanges")),
    stub!(63, Some("AppxRegisterPackage")),
    stub!(64, Some("IsPackageMetadataUnderSystemMetadata")),
    stub!(65, Some("GetMetadataRootForPackage")),
    stub!(66, Some("ClientGetAllPackagesToBeInstalledForUser")),
    stub!(67, Some("ClientDeleteAllPackagesFromMainPackageArray")),
    stub!(
        68,
        Some("GetPackageRegistrationStatusForUserAndDefaultAccount"),
    ),
    stub!(69, Some("UpdateAgentGetDownloadingPackageCount")),
    stub!(70, Some("PreRegisterPackagesInContainer")),
    stub!(71, Some("EnsurePackageFamiliesAreRegisteredInContainer")),
    stub!(72, Some("RemovePackageFromContainer")),
    stub!(73, Some("HasPackageFamilyBeenRegisteredForUser")),
    stub!(74, Some("CleanupProfileForUser")),
    stub!(75, Some("AppxRemoveAllPackagesForUserSid")),
    stub!(76, Some("AppxCreateSharedLocalFolderForFamilyName")),
    stub!(77, Some("AppxDoesSharedLocalFolderExistForFamilyName")),
    stub!(78, Some("AppxValidatePackages")),
    stub!(79, Some("CheckForUpdatesAndWaitForInstallerIfNeeded")),
    private_stdcall!(80, "DllCanUnloadNow", 0),
    private_stdcall!(81, "DllGetActivationFactory", 2),
    private_stdcall!(82, "DllGetClassObject", 3),
];

/// The entry with this name, if the spec file declares one. Names are case-sensitive.
pub fn find_export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.name == Some(name))
}

/// The entry with this ordinal, if the spec file assigns one.
pub fn find_export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}
