/// How `dlls/sas/sas.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
}

/// `MODULE` from `dlls/sas/Makefile.in`.
pub const MODULE_NAME: &str = "sas.dll";

/// One public entry in `sas.spec` and the PE export table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// Export ordinal. The name lookup and this ordinal identify the same entry.
    pub ordinal: u16,
    /// Export name. Name lookups are case-sensitive.
    pub name: &'static str,
    /// Behavior declared for this entry in `sas.spec`.
    pub kind: ExportKind,
}

/// Ordinal assigned to `SendSAS` by `winebuild` for the `@ stub SendSAS` declaration.
pub const SEND_SAS_ORDINAL: u16 = 1;

/// The `sas.spec` export table, in spec order. The oracle PE has one named function at ordinal 1.
pub const EXPORTS: [Export; 1] = [Export {
    ordinal: SEND_SAS_ORDINAL,
    name: "SendSAS",
    kind: ExportKind::Stub,
}];

/// Looks up a public export by exact name.
#[must_use]
pub fn export_by_name(name: &str) -> Option<Export> {
    EXPORTS.iter().copied().find(|export| export.name == name)
}

/// Looks up a public export by ordinal.
#[must_use]
pub fn export_by_ordinal(ordinal: u16) -> Option<Export> {
    EXPORTS
        .iter()
        .copied()
        .find(|export| export.ordinal == ordinal)
}

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
#[must_use]
pub fn export_kind(name: &str) -> Option<ExportKind> {
    export_by_name(name).map(|export| export.kind)
}

/// The kind of the export at `ordinal`, or `None` when no export has that ordinal.
#[must_use]
pub fn export_kind_by_ordinal(ordinal: u16) -> Option<ExportKind> {
    export_by_ordinal(ordinal).map(|export| export.kind)
}
