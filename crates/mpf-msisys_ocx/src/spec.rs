//! Export declarations from `dlls/msisys.ocx/msisys.ocx.spec` and link imports from `Makefile.in`.

/// How `msisys.ocx.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// Declared `-private` in the spec and implemented in `dlls/msisys.ocx/msisys.c`.
    PrivateImplemented,
    /// Declared `-private` in the spec with no body in `dlls/msisys.ocx/msisys.c`.
    PrivateWithoutBody,
}

/// Export record from `msisys.ocx.spec`, in spec order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// Exported name.
    pub name: &'static str,
    /// Winebuild-assigned ordinal.
    pub ordinal: u16,
    /// Whether the spec has a C body for this export.
    pub kind: ExportKind,
}

/// Import libraries declared by `IMPORTS` in Wine's `dlls/msisys.ocx/Makefile.in`.
pub const IMPORTS: [&str; 1] = ["uuid"];

/// All exports from `msisys.ocx.spec`, in spec order.
pub const EXPORTS: [Export; 4] = [
    Export {
        name: "DllCanUnloadNow",
        ordinal: 1,
        kind: ExportKind::PrivateWithoutBody,
    },
    Export {
        name: "DllGetClassObject",
        ordinal: 2,
        kind: ExportKind::PrivateImplemented,
    },
    Export {
        name: "DllRegisterServer",
        ordinal: 3,
        kind: ExportKind::PrivateWithoutBody,
    },
    Export {
        name: "DllUnregisterServer",
        ordinal: 4,
        kind: ExportKind::PrivateWithoutBody,
    },
];

/// Returns how `msisys.ocx.spec` declares `name`, or `None` if it is not exported.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|export| export.name == name)
        .map(|export| export.kind)
}
