//! Export declarations from `dlls/msctfmonitor/msctfmonitor.spec`.

/// How `msctfmonitor.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall` with a body in `dlls/msctfmonitor/main.c`.
    Implemented,
    /// `@ stdcall -private` with the default body from `libs/winecrt0`.
    WinecrtDefault,
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through `wine_spec_unimplemented_stub`.
    Stub,
}

/// Argument types in a Wine spec signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportArg {
    /// `long`, a 32-bit integer.
    Long,
}

/// One export from `msctfmonitor.spec`, in spec order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
    pub args: &'static [ExportArg],
    pub private: bool,
}

impl Export {
    /// Whether winebuild includes this entry in ordinary import libraries.
    #[must_use]
    pub fn importable(self) -> bool {
        !self.private
    }

    /// Stack-argument byte count on i386.
    #[must_use]
    pub fn stdcall_arg_bytes(self) -> u32 {
        self.args.len() as u32 * 4
    }
}

/// The `msctfmonitor.spec` export table with automatic ordinals.
pub const EXPORTS: [Export; 7] = [
    Export {
        ordinal: 1,
        name: "DllCanUnloadNow",
        kind: ExportKind::WinecrtDefault,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 2,
        name: "DllGetClassObject",
        kind: ExportKind::Stub,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 3,
        name: "DllRegisterServer",
        kind: ExportKind::WinecrtDefault,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 4,
        name: "DllUnregisterServer",
        kind: ExportKind::WinecrtDefault,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 5,
        name: "DoMsCtfMonitor",
        kind: ExportKind::Stub,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 6,
        name: "InitLocalMsCtfMonitor",
        kind: ExportKind::Implemented,
        args: &[ExportArg::Long],
        private: false,
    },
    Export {
        ordinal: 7,
        name: "UnInitLocalMsCtfMonitor",
        kind: ExportKind::Stub,
        args: &[],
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
        .find(|entry| entry.name == name && entry.importable())
        .map(|entry| entry.ordinal)
}
