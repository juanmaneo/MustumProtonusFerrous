//! Export declarations from `dlls/connect/connect.spec`.

/// How `connect.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall` with a body in `dlls/connect/main.c`.
    Implemented,
    /// `@ stdcall -private` with the default body from `libs/winecrt0`.
    WinecrtDefault,
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through `wine_spec_unimplemented_stub`.
    Stub,
}

/// One export from `connect.spec`, in spec order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
    pub private: bool,
}

/// The `connect.spec` export table with automatic ordinals.
pub const EXPORTS: [Export; 15] = [
    Export {
        ordinal: 1,
        name: "AddConnectionOptionListEntries",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 2,
        name: "CreateVPNConnection",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 3,
        name: "DllCanUnloadNow",
        kind: ExportKind::WinecrtDefault,
        private: true,
    },
    Export {
        ordinal: 4,
        name: "DllGetClassObject",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 5,
        name: "GetInternetConnected",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 6,
        name: "GetNetworkConnected",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 7,
        name: "GetVPNConnected",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 8,
        name: "HrIsInternetConnected",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 9,
        name: "HrIsInternetConnectedGUID",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 10,
        name: "IsInternetConnected",
        kind: ExportKind::Implemented,
        private: false,
    },
    Export {
        ordinal: 11,
        name: "IsInternetConnectedGUID",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 12,
        name: "IsUniqueConnectionName",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 13,
        name: "RegisterPageWithPage",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 14,
        name: "UnregisterPage",
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        ordinal: 15,
        name: "UnregisterPagesLink",
        kind: ExportKind::Stub,
        private: true,
    },
];

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| entry.kind)
}

/// The PE export ordinal of `name`, or `None` when the spec does not export it.
pub fn export_ordinal(name: &str) -> Option<u16> {
    EXPORTS
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| entry.ordinal)
}

/// The ordinal of an entry available through an ordinary Wine import library.
pub fn import_ordinal(name: &str) -> Option<u16> {
    EXPORTS
        .iter()
        .find(|entry| entry.name == name && !entry.private)
        .map(|entry| entry.ordinal)
}
