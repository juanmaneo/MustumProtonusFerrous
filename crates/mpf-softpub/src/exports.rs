/// How `dlls/softpub/softpub.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
    /// `stdcall module.function`: forwarded to `function` in `module`.
    Forward {
        module: &'static str,
        function: &'static str,
    },
}

/// One line of `dlls/softpub/softpub.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    /// Parameter tokens from the spec line, in declaration order.
    pub arguments: &'static str,
    /// `PRIVATE` in the `winebuild --def` output. The spec sets it with `-private`, and winebuild
    /// sets it for every `stub`.
    pub private: bool,
    pub kind: ExportKind,
}

/// The `softpub.spec` export table, in spec order. Twenty-one entries forward to `wintrust`.
pub const EXPORTS: [Export; 24] = [
    Export {
        ordinal: 1,
        name: "GenericChainCertificateTrust",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "GenericChainCertificateTrust",
        },
    },
    Export {
        ordinal: 2,
        name: "GenericChainFinalProv",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "GenericChainFinalProv",
        },
    },
    Export {
        ordinal: 3,
        name: "HTTPSCertificateTrust",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "HTTPSCertificateTrust",
        },
    },
    Export {
        ordinal: 4,
        name: "SoftpubDefCertInit",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubDefCertInit",
        },
    },
    Export {
        ordinal: 5,
        name: "SoftpubFreeDefUsageCallData",
        arguments: "",
        private: true,
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 6,
        name: "SoftpubLoadDefUsageCallData",
        arguments: "",
        private: true,
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 7,
        name: "AddPersonalTrustDBPages",
        arguments: "",
        private: true,
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 8,
        name: "DllRegisterServer",
        arguments: "",
        private: true,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubDllRegisterServer",
        },
    },
    Export {
        ordinal: 9,
        name: "DllUnregisterServer",
        arguments: "",
        private: true,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubDllUnregisterServer",
        },
    },
    Export {
        ordinal: 10,
        name: "DriverCleanupPolicy",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "DriverCleanupPolicy",
        },
    },
    Export {
        ordinal: 11,
        name: "DriverFinalPolicy",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "DriverFinalPolicy",
        },
    },
    Export {
        ordinal: 12,
        name: "DriverInitializePolicy",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "DriverInitializePolicy",
        },
    },
    Export {
        ordinal: 13,
        name: "FindCertsByIssuer",
        arguments: "ptr ptr ptr ptr long wstr long",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "FindCertsByIssuer",
        },
    },
    Export {
        ordinal: 14,
        name: "HTTPSFinalProv",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "HTTPSFinalProv",
        },
    },
    Export {
        ordinal: 15,
        name: "OfficeCleanupPolicy",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "OfficeCleanupPolicy",
        },
    },
    Export {
        ordinal: 16,
        name: "OfficeInitializePolicy",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "OfficeInitializePolicy",
        },
    },
    Export {
        ordinal: 17,
        name: "OpenPersonalTrustDBDialog",
        arguments: "long",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "OpenPersonalTrustDBDialog",
        },
    },
    Export {
        ordinal: 18,
        name: "SoftpubAuthenticode",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubAuthenticode",
        },
    },
    Export {
        ordinal: 19,
        name: "SoftpubCheckCert",
        arguments: "ptr long long long",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubCheckCert",
        },
    },
    Export {
        ordinal: 20,
        name: "SoftpubCleanup",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubCleanup",
        },
    },
    Export {
        ordinal: 21,
        name: "SoftpubDumpStructure",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubDumpStructure",
        },
    },
    Export {
        ordinal: 22,
        name: "SoftpubInitialize",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubInitialize",
        },
    },
    Export {
        ordinal: 23,
        name: "SoftpubLoadMessage",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubLoadMessage",
        },
    },
    Export {
        ordinal: 24,
        name: "SoftpubLoadSignature",
        arguments: "ptr",
        private: false,
        kind: ExportKind::Forward {
            module: "wintrust",
            function: "SoftpubLoadSignature",
        },
    },
];

impl Export {
    /// The number of bytes a 32-bit stdcall entry removes from the stack.
    pub fn stack_bytes(self) -> u32 {
        4 * self.arguments.split_whitespace().count() as u32
    }
}

/// The export named `name`, or `None` when `softpub.spec` does not export it. Names are
/// case-sensitive.
pub fn find_export(name: &str) -> Option<Export> {
    EXPORTS.iter().find(|export| export.name == name).copied()
}

/// The `(module, function)` that a call to `name` is forwarded to, or `None` when `name` is not
/// exported or is a `stub`.
pub fn forward_target(name: &str) -> Option<(&'static str, &'static str)> {
    match find_export(name)?.kind {
        ExportKind::Forward { module, function } => Some((module, function)),
        ExportKind::Stub => None,
    }
}
