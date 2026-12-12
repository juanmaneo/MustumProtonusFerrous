/// `MODULE` from Wine's `dlls/sccbase/Makefile.in`.
pub const MODULE_NAME: &str = "sccbase.dll";

/// `EXTRADLLFLAGS` from Wine's `dlls/sccbase/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wb,--prefer-native"];

/// How `dlls/sccbase/sccbase.spec` declares a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
    /// `stdcall -private`: a private runtime export, not a `@ stub`. The reference directory has
    /// no implementation body for it.
    StdcallPrivate,
}

/// The `sccbase.spec` declarations, in spec order, including the two `-private` entries.
pub const EXPORTS: [(&str, ExportKind); 26] = [
    ("CPAcquireContext", ExportKind::Stub),
    ("CPAcquireContextW", ExportKind::Stub),
    ("CPCreateHash", ExportKind::Stub),
    ("CPDecrypt", ExportKind::Stub),
    ("CPDeriveKey", ExportKind::Stub),
    ("CPDestroyHash", ExportKind::Stub),
    ("CPDestroyKey", ExportKind::Stub),
    ("CPEncrypt", ExportKind::Stub),
    ("CPExportKey", ExportKind::Stub),
    ("CPGenKey", ExportKind::Stub),
    ("CPGenRandom", ExportKind::Stub),
    ("CPGetHashParam", ExportKind::Stub),
    ("CPGetKeyParam", ExportKind::Stub),
    ("CPGetProvParam", ExportKind::Stub),
    ("CPGetUserKey", ExportKind::Stub),
    ("CPHashData", ExportKind::Stub),
    ("CPHashSessionKey", ExportKind::Stub),
    ("CPImportKey", ExportKind::Stub),
    ("CPReleaseContext", ExportKind::Stub),
    ("CPSetHashParam", ExportKind::Stub),
    ("CPSetKeyParam", ExportKind::Stub),
    ("CPSetProvParam", ExportKind::Stub),
    ("CPSignHash", ExportKind::Stub),
    ("CPVerifySignature", ExportKind::Stub),
    ("DllRegisterServer", ExportKind::StdcallPrivate),
    ("DllUnregisterServer", ExportKind::StdcallPrivate),
];

/// The ordinal of `name`, or `None` when the spec does not declare such a name.
/// Names are case-sensitive. Ordinals are assigned in spec order, including private entries.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    EXPORTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, kind)| kind)
}

/// The ordinal winebuild assigns to `name`, or `None` when the spec does not declare it.
pub fn export_ordinal(name: &str) -> Option<u16> {
    EXPORTS
        .iter()
        .position(|(n, _)| *n == name)
        .map(|index| index as u16 + 1)
}
