/// How `dlls/inkobj/inkobj.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// Implemented by `dlls/inkobj/inkobj.c`.
    Implemented,
    /// Supplied by a shared Wine CRT default implementation.
    WineDefault,
}

/// Argument types in a Wine spec signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportArg {
    /// `ptr`, passed as a pointer.
    Ptr,
}

/// One `inkobj.spec` entry, in spec order.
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

/// `inkobj.spec` entries with their automatic ordinals.
pub const EXPORTS: [Export; 4] = [
    Export {
        ordinal: 1,
        name: "DllCanUnloadNow",
        kind: ExportKind::WineDefault,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 2,
        name: "DllGetClassObject",
        kind: ExportKind::Implemented,
        args: &[ExportArg::Ptr, ExportArg::Ptr, ExportArg::Ptr],
        private: true,
    },
    Export {
        ordinal: 3,
        name: "DllRegisterServer",
        kind: ExportKind::WineDefault,
        args: &[],
        private: true,
    },
    Export {
        ordinal: 4,
        name: "DllUnregisterServer",
        kind: ExportKind::WineDefault,
        args: &[],
        private: true,
    },
];

fn export(name: &str) -> Option<Export> {
    EXPORTS.iter().copied().find(|entry| entry.name == name)
}

/// Returns how `inkobj.spec` declares `name`, or `None` if it is not exported.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    export(name).map(|entry| entry.kind)
}

/// The PE export ordinal of `name`, or `None` when the spec does not export it.
pub fn export_ordinal(name: &str) -> Option<u16> {
    export(name).map(|entry| entry.ordinal)
}

/// The ordinal of an entry available through an ordinary Wine import library.
pub fn import_ordinal(name: &str) -> Option<u16> {
    export(name)
        .filter(|entry| entry.importable())
        .map(|entry| entry.ordinal)
}
