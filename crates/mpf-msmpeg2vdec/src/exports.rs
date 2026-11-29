//! Export table of `dlls/msmpeg2vdec/msmpeg2vdec.spec` for x86_64.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Implemented,
    Stub,
}

pub const EXPORTS: &[(&str, ExportKind)] = &[
    ("GetH264DecoderFunctionTable", ExportKind::Stub),
    ("?GetSurface@CVIDEOfilter@@QEAAJHPEAEJ@Z", ExportKind::Stub),
    (
        "?GetSurfaceSize@CVIDEOfilter@@QEAAJHPEAJ@Z",
        ExportKind::Stub,
    ),
    ("?LoadSurface@CVIDEOfilter@@QEAAJHPEAEK@Z", ExportKind::Stub),
    ("DllCanUnloadNow", ExportKind::Implemented),
    ("DllGetClassObject", ExportKind::Implemented),
    ("DllRegisterServer", ExportKind::Implemented),
    ("DllUnregisterServer", ExportKind::Implemented),
];

/// Looks up an export name in the x86_64 `msmpeg2vdec.spec` table.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|&&(entry, _)| entry == name)
        .map(|&(_, kind)| kind)
}
