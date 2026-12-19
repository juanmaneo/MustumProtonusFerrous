/// How `dlls/initpki/initpki.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
    /// `@ stdcall -private`: Wine's shared `winecrt0` registration wrapper; no DLL-local body.
    StdcallPrivate,
}

/// The `initpki.spec` export table, in spec order.
pub const EXPORTS: [(&str, ExportKind); 4] = [
    ("DllInstall", ExportKind::Stub),
    ("DllRegisterServer", ExportKind::StdcallPrivate),
    ("DllUnregisterServer", ExportKind::StdcallPrivate),
    ("InitializePKI", ExportKind::Stub),
];

/// `EXTRADLLFLAGS` from `dlls/initpki/Makefile.in`, split on whitespace.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--prefer-native"];

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, kind)| kind)
}
