//! The `dlls/version/version.spec` export table.
//!
//! `VerInstallFileA/W` are implemented here. The `-import` exports are imported
//! from `kernelbase` and re-exported by `version.dll`; `VerLanguageNameA/W` are
//! explicit forwarders to `kernel32`.

/// How `dlls/version/version.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall`: a real function, ported under its snake_case name.
    Stdcall,
    /// `@ stdcall NAME TARGET`: an alias of `TARGET`.
    Alias(&'static str),
    /// `@ stdcall -import`: an implementation imported from another module and
    /// re-exported by this DLL.
    Import(&'static str),
    /// `@ stdcall ... DLL.NAME`: a forwarder to another DLL.
    Forward(&'static str),
    /// `@ stub`: raises `EXCEPTION_WINE_STUB`.
    Stub,
}

/// The `version.spec` export table, in spec order.
pub const EXPORTS: [(&str, ExportKind); 16] = [
    ("GetFileVersionInfoA", ExportKind::Import("kernelbase")),
    ("GetFileVersionInfoExA", ExportKind::Import("kernelbase")),
    ("GetFileVersionInfoExW", ExportKind::Import("kernelbase")),
    ("GetFileVersionInfoSizeA", ExportKind::Import("kernelbase")),
    (
        "GetFileVersionInfoSizeExA",
        ExportKind::Import("kernelbase"),
    ),
    (
        "GetFileVersionInfoSizeExW",
        ExportKind::Import("kernelbase"),
    ),
    ("GetFileVersionInfoSizeW", ExportKind::Import("kernelbase")),
    ("GetFileVersionInfoW", ExportKind::Import("kernelbase")),
    ("VerFindFileA", ExportKind::Import("kernelbase")),
    ("VerFindFileW", ExportKind::Import("kernelbase")),
    ("VerInstallFileA", ExportKind::Stdcall),
    ("VerInstallFileW", ExportKind::Stdcall),
    ("VerLanguageNameA", ExportKind::Forward("kernel32")),
    ("VerLanguageNameW", ExportKind::Forward("kernel32")),
    ("VerQueryValueA", ExportKind::Import("kernelbase")),
    ("VerQueryValueW", ExportKind::Import("kernelbase")),
];

/// The kind of `name`, or `None` when the spec does not export it. Names are
/// case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, kind)| kind)
}

#[cfg(test)]
mod tests {
    use super::{export_kind, ExportKind, EXPORTS};

    #[test]
    fn export_table_matches_version_spec_kinds_and_order() {
        assert_eq!(
            EXPORTS,
            [
                ("GetFileVersionInfoA", ExportKind::Import("kernelbase")),
                ("GetFileVersionInfoExA", ExportKind::Import("kernelbase")),
                ("GetFileVersionInfoExW", ExportKind::Import("kernelbase")),
                ("GetFileVersionInfoSizeA", ExportKind::Import("kernelbase")),
                (
                    "GetFileVersionInfoSizeExA",
                    ExportKind::Import("kernelbase")
                ),
                (
                    "GetFileVersionInfoSizeExW",
                    ExportKind::Import("kernelbase")
                ),
                ("GetFileVersionInfoSizeW", ExportKind::Import("kernelbase")),
                ("GetFileVersionInfoW", ExportKind::Import("kernelbase")),
                ("VerFindFileA", ExportKind::Import("kernelbase")),
                ("VerFindFileW", ExportKind::Import("kernelbase")),
                ("VerInstallFileA", ExportKind::Stdcall),
                ("VerInstallFileW", ExportKind::Stdcall),
                ("VerLanguageNameA", ExportKind::Forward("kernel32")),
                ("VerLanguageNameW", ExportKind::Forward("kernel32")),
                ("VerQueryValueA", ExportKind::Import("kernelbase")),
                ("VerQueryValueW", ExportKind::Import("kernelbase")),
            ]
        );
        assert_eq!(EXPORTS.len(), 16);
        assert_eq!(
            export_kind("GetFileVersionInfoA"),
            Some(ExportKind::Import("kernelbase"))
        );
        assert_eq!(
            export_kind("VerLanguageNameW"),
            Some(ExportKind::Forward("kernel32"))
        );
        assert_eq!(export_kind("verlanguageNameW"), None);
    }
}
