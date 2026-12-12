//! The `dlls/version/version.spec` export table.
//!
//! `VerInstallFileA/W` are implemented here. The other exports are imports
//! from `kernelbase` (version information and `VerFindFile`) or forwards to
//! `kernel32` (`VerLanguageName`), matching the spec's `-import`/target
//! syntax.

/// How `dlls/version/version.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall`: a real function, ported under its snake_case name.
    Stdcall,
    /// `@ stdcall NAME TARGET`: an alias of `TARGET`.
    Alias(&'static str),
    /// `@ stdcall ... DLL.NAME`: a forwarder to another DLL.
    Forward(&'static str),
    /// `@ stub`: raises `EXCEPTION_WINE_STUB`.
    Stub,
}

/// The `version.spec` export table, in spec order.
pub const EXPORTS: [(&str, ExportKind); 16] = [
    ("GetFileVersionInfoA", ExportKind::Forward("kernelbase")),
    ("GetFileVersionInfoExA", ExportKind::Forward("kernelbase")),
    ("GetFileVersionInfoExW", ExportKind::Forward("kernelbase")),
    ("GetFileVersionInfoSizeA", ExportKind::Forward("kernelbase")),
    (
        "GetFileVersionInfoSizeExA",
        ExportKind::Forward("kernelbase"),
    ),
    (
        "GetFileVersionInfoSizeExW",
        ExportKind::Forward("kernelbase"),
    ),
    ("GetFileVersionInfoSizeW", ExportKind::Forward("kernelbase")),
    ("GetFileVersionInfoW", ExportKind::Forward("kernelbase")),
    ("VerFindFileA", ExportKind::Forward("kernelbase")),
    ("VerFindFileW", ExportKind::Forward("kernelbase")),
    ("VerInstallFileA", ExportKind::Stdcall),
    ("VerInstallFileW", ExportKind::Stdcall),
    ("VerLanguageNameA", ExportKind::Forward("kernel32")),
    ("VerLanguageNameW", ExportKind::Forward("kernel32")),
    ("VerQueryValueA", ExportKind::Forward("kernelbase")),
    ("VerQueryValueW", ExportKind::Forward("kernelbase")),
];

/// The kind of `name`, or `None` when the spec does not export it. Names are
/// case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, kind)| kind)
}
