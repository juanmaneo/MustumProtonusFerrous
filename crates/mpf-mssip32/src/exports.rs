/// How `dlls/mssip32/mssip32.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
    /// `@ stdcall -private`: callable by name/ordinal but omitted from import libraries.
    StdcallPrivate,
}

/// One row of the `mssip32.spec` export table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: &'static str,
    /// Ordinal assigned by winebuild in spec order.
    pub ordinal: u16,
    pub kind: ExportKind,
    /// `PRIVATE` in the `.def` emitted by winebuild; the symbol is not importable by link name.
    pub private: bool,
}

/// The `mssip32.spec` table, in spec order.
pub const EXPORTS: [Export; 9] = [
    Export {
        name: "CryptSIPGetInfo",
        ordinal: 1,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "CryptSIPGetRegWorkingFlags",
        ordinal: 2,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "CryptSIPCreateIndirectData",
        ordinal: 3,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "CryptSIPGetSignedDataMsg",
        ordinal: 4,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "CryptSIPPutSignedDataMsg",
        ordinal: 5,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "CryptSIPRemoveSignedDataMsg",
        ordinal: 6,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "CryptSIPVerifyIndirectData",
        ordinal: 7,
        kind: ExportKind::Stub,
        private: true,
    },
    Export {
        name: "DllRegisterServer",
        ordinal: 8,
        kind: ExportKind::StdcallPrivate,
        private: true,
    },
    Export {
        name: "DllUnregisterServer",
        ordinal: 9,
        kind: ExportKind::StdcallPrivate,
        private: true,
    },
];

/// The export named `name`, or `None` when the spec does not export it. Names are case-sensitive.
pub fn export(name: &str) -> Option<Export> {
    EXPORTS.iter().find(|entry| entry.name == name).copied()
}

/// The kind of `name`, or `None` when the spec does not export it.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    export(name).map(|entry| entry.kind)
}
