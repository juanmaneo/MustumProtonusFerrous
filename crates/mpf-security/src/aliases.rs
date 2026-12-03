//! Safe, data-only aliases for the forwarded exports in `security.dll`.
//!
//! Resolving an alias returns its declared forward target as metadata. It does not load a DLL or
//! invoke the forwarded API.

/// One named `security.dll` export and the target recorded in its PE forwarder string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportAlias {
    /// The name exported by `security.dll`.
    pub export_name: &'static str,
    /// The ordinal assigned to the export in the PE export directory.
    pub ordinal: u16,
    /// The forward target module, without a file extension.
    pub target_dll: &'static str,
    /// The forwarded symbol name.
    pub target_name: &'static str,
}

/// Complete PE-verified forwarding table for `security.dll`.
pub const EXPORT_ALIASES: [ExportAlias; 36] = [
    ExportAlias {
        export_name: "AcceptSecurityContext",
        ordinal: 1,
        target_dll: "secur32",
        target_name: "AcceptSecurityContext",
    },
    ExportAlias {
        export_name: "AcquireCredentialsHandleA",
        ordinal: 2,
        target_dll: "secur32",
        target_name: "AcquireCredentialsHandleA",
    },
    ExportAlias {
        export_name: "AcquireCredentialsHandleW",
        ordinal: 3,
        target_dll: "secur32",
        target_name: "AcquireCredentialsHandleW",
    },
    ExportAlias {
        export_name: "AddSecurityPackageA",
        ordinal: 4,
        target_dll: "secur32",
        target_name: "AddSecurityPackageA",
    },
    ExportAlias {
        export_name: "AddSecurityPackageW",
        ordinal: 5,
        target_dll: "secur32",
        target_name: "AddSecurityPackageW",
    },
    ExportAlias {
        export_name: "ApplyControlToken",
        ordinal: 6,
        target_dll: "secur32",
        target_name: "ApplyControlToken",
    },
    ExportAlias {
        export_name: "CompleteAuthToken",
        ordinal: 7,
        target_dll: "secur32",
        target_name: "CompleteAuthToken",
    },
    ExportAlias {
        export_name: "DecryptMessage",
        ordinal: 8,
        target_dll: "secur32",
        target_name: "DecryptMessage",
    },
    ExportAlias {
        export_name: "DeleteSecurityContext",
        ordinal: 9,
        target_dll: "secur32",
        target_name: "DeleteSecurityContext",
    },
    ExportAlias {
        export_name: "DeleteSecurityPackageA",
        ordinal: 10,
        target_dll: "secur32",
        target_name: "DeleteSecurityPackageA",
    },
    ExportAlias {
        export_name: "DeleteSecurityPackageW",
        ordinal: 11,
        target_dll: "secur32",
        target_name: "DeleteSecurityPackageW",
    },
    ExportAlias {
        export_name: "EncryptMessage",
        ordinal: 12,
        target_dll: "secur32",
        target_name: "EncryptMessage",
    },
    ExportAlias {
        export_name: "EnumerateSecurityPackagesA",
        ordinal: 13,
        target_dll: "secur32",
        target_name: "EnumerateSecurityPackagesA",
    },
    ExportAlias {
        export_name: "EnumerateSecurityPackagesW",
        ordinal: 14,
        target_dll: "secur32",
        target_name: "EnumerateSecurityPackagesW",
    },
    ExportAlias {
        export_name: "ExportSecurityContext",
        ordinal: 15,
        target_dll: "secur32",
        target_name: "ExportSecurityContext",
    },
    ExportAlias {
        export_name: "FreeContextBuffer",
        ordinal: 16,
        target_dll: "secur32",
        target_name: "FreeContextBuffer",
    },
    ExportAlias {
        export_name: "FreeCredentialsHandle",
        ordinal: 17,
        target_dll: "secur32",
        target_name: "FreeCredentialsHandle",
    },
    ExportAlias {
        export_name: "ImpersonateSecurityContext",
        ordinal: 18,
        target_dll: "secur32",
        target_name: "ImpersonateSecurityContext",
    },
    ExportAlias {
        export_name: "ImportSecurityContextA",
        ordinal: 19,
        target_dll: "secur32",
        target_name: "ImportSecurityContextA",
    },
    ExportAlias {
        export_name: "ImportSecurityContextW",
        ordinal: 20,
        target_dll: "secur32",
        target_name: "ImportSecurityContextW",
    },
    ExportAlias {
        export_name: "InitSecurityInterfaceA",
        ordinal: 21,
        target_dll: "secur32",
        target_name: "InitSecurityInterfaceA",
    },
    ExportAlias {
        export_name: "InitSecurityInterfaceW",
        ordinal: 22,
        target_dll: "secur32",
        target_name: "InitSecurityInterfaceW",
    },
    ExportAlias {
        export_name: "InitializeSecurityContextA",
        ordinal: 23,
        target_dll: "secur32",
        target_name: "InitializeSecurityContextA",
    },
    ExportAlias {
        export_name: "InitializeSecurityContextW",
        ordinal: 24,
        target_dll: "secur32",
        target_name: "InitializeSecurityContextW",
    },
    ExportAlias {
        export_name: "MakeSignature",
        ordinal: 25,
        target_dll: "secur32",
        target_name: "MakeSignature",
    },
    ExportAlias {
        export_name: "QueryContextAttributesA",
        ordinal: 26,
        target_dll: "secur32",
        target_name: "QueryContextAttributesA",
    },
    ExportAlias {
        export_name: "QueryContextAttributesW",
        ordinal: 27,
        target_dll: "secur32",
        target_name: "QueryContextAttributesW",
    },
    ExportAlias {
        export_name: "QueryCredentialsAttributesA",
        ordinal: 28,
        target_dll: "secur32",
        target_name: "QueryCredentialsAttributesA",
    },
    ExportAlias {
        export_name: "QueryCredentialsAttributesW",
        ordinal: 29,
        target_dll: "secur32",
        target_name: "QueryCredentialsAttributesW",
    },
    ExportAlias {
        export_name: "QuerySecurityContextToken",
        ordinal: 30,
        target_dll: "secur32",
        target_name: "QuerySecurityContextToken",
    },
    ExportAlias {
        export_name: "QuerySecurityPackageInfoA",
        ordinal: 31,
        target_dll: "secur32",
        target_name: "QuerySecurityPackageInfoA",
    },
    ExportAlias {
        export_name: "QuerySecurityPackageInfoW",
        ordinal: 32,
        target_dll: "secur32",
        target_name: "QuerySecurityPackageInfoW",
    },
    ExportAlias {
        export_name: "RevertSecurityContext",
        ordinal: 33,
        target_dll: "secur32",
        target_name: "RevertSecurityContext",
    },
    ExportAlias {
        export_name: "SealMessage",
        ordinal: 34,
        target_dll: "secur32",
        target_name: "SealMessage",
    },
    ExportAlias {
        export_name: "UnsealMessage",
        ordinal: 35,
        target_dll: "secur32",
        target_name: "UnsealMessage",
    },
    ExportAlias {
        export_name: "VerifySignature",
        ordinal: 36,
        target_dll: "secur32",
        target_name: "VerifySignature",
    },
];

/// Resolve an exact, case-sensitive `security.dll` export name to its fixed forward target.
pub fn resolve_export_alias(name: &str) -> Option<&'static ExportAlias> {
    EXPORT_ALIASES
        .iter()
        .find(|alias| alias.export_name == name)
}

/// Resolve a `security.dll` export ordinal to its fixed forward target.
pub fn resolve_export_alias_by_ordinal(ordinal: u16) -> Option<&'static ExportAlias> {
    EXPORT_ALIASES.iter().find(|alias| alias.ordinal == ordinal)
}
