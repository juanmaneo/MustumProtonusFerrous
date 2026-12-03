//! The `dlls/slc/slc.spec` export table.

/// How `slc.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall` with a body in `slc.c`.
    Stdcall,
    /// `@ stdcall` forwarded to the named DLL.
    Forward(&'static str),
    /// `@ stub`: no body.
    Stub,
}

const SPPC: ExportKind = ExportKind::Forward("sppc");

/// The `slc.spec` exports, in spec order.
pub const EXPORTS: [(&str, ExportKind); 41] = [
    ("SLpAuthenticateGenuineTicketResponse", ExportKind::Stub),
    ("SLpBeginGenuineTicketTransaction", ExportKind::Stub),
    ("SLpCheckProductKey", ExportKind::Stub),
    ("SLpGetGenuineBlob", ExportKind::Stub),
    ("SLpGetGenuineLocal", ExportKind::Stub),
    ("SLpGetLicenseAcquisitionInfo", ExportKind::Stub),
    ("SLpGetMachineUGUID", ExportKind::Stub),
    ("SLpVLActivateProduct", ExportKind::Stub),
    ("SLClose", SPPC),
    ("SLConsumeRight", ExportKind::Stub),
    ("SLConsumeWindowsRight", ExportKind::Stub),
    ("SLDepositOfflineConfirmationId", ExportKind::Stub),
    ("SLFireEvent", ExportKind::Stub),
    ("SLGenerateOfflineInstallationId", ExportKind::Stub),
    ("SLGetInstalledSAMLicenseApplications", ExportKind::Stub),
    ("SLGetLicense", ExportKind::Stub),
    ("SLGetLicenseFileId", ExportKind::Stub),
    ("SLGetLicenseInformation", ExportKind::Stub),
    ("SLGetLicensingStatusInformation", SPPC),
    ("SLGetPKeyId", ExportKind::Stub),
    ("SLGetPKeyInformation", ExportKind::Stub),
    ("SLGetPolicyInformation", ExportKind::Stub),
    ("SLGetPolicyInformationDWORD", ExportKind::Stub),
    ("SLGetProductSkuInformation", ExportKind::Stub),
    ("SLGetSAMLicense", ExportKind::Stub),
    ("SLGetSLIDList", ExportKind::Stub),
    ("SLGetServiceInformation", ExportKind::Stub),
    ("SLGetWindowsInformation", ExportKind::Stdcall),
    ("SLGetWindowsInformationDWORD", ExportKind::Stdcall),
    ("SLInstallLicense", ExportKind::Stub),
    ("SLInstallProofOfPurchase", ExportKind::Stub),
    ("SLInstallSAMLicense", ExportKind::Stub),
    ("SLOpen", SPPC),
    ("SLReArmWindows", ExportKind::Stub),
    ("SLRegisterEvent", ExportKind::Stub),
    ("SLRegisterWindowsEvent", ExportKind::Stub),
    ("SLUninstallLicense", ExportKind::Stub),
    ("SLUninstallProofOfPurchase", ExportKind::Stub),
    ("SLUninstallSAMLicense", ExportKind::Stub),
    ("SLUnregisterEvent", ExportKind::Stub),
    ("SLUnregisterWindowsEvent", ExportKind::Stub),
];

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
#[must_use]
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|(exported, _)| *exported == name)
        .map(|&(_, kind)| kind)
}
