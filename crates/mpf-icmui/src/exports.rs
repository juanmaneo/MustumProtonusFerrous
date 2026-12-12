/// Export kind declared by `dlls/icmui/icmui.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// An implementation declared with `@ stdcall`.
    Stdcall,
    /// A Wine-generated stub that raises `EXCEPTION_WINE_STUB`.
    Stub,
}

/// Argument types in a Wine spec signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportArg {
    /// `ptr`, passed as a pointer.
    Ptr,
}

/// One `icmui.spec` export entry, in spec order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
    pub args: &'static [ExportArg],
}

impl Export {
    /// Whether winebuild includes this entry in ordinary import libraries.
    /// Wine 11.22 marks `@ stub` exports `PRIVATE` in generated `.def` files.
    #[must_use]
    pub fn importable(self) -> bool {
        matches!(self.kind, ExportKind::Stdcall)
    }

    /// Stack-argument byte count on i386. Stub exports have no spec signature.
    #[must_use]
    pub fn stdcall_arg_bytes(self) -> Option<u32> {
        if !matches!(self.kind, ExportKind::Stdcall) {
            return None;
        }
        Some(self.args.len() as u32 * 4)
    }
}

/// `icmui.spec` exports and the ordinals assigned by winebuild.
pub const EXPORTS: [Export; 2] = [
    Export {
        ordinal: 1,
        name: "SetupColorMatchingA",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 2,
        name: "SetupColorMatchingW",
        kind: ExportKind::Stdcall,
        args: &[ExportArg::Ptr],
    },
];

fn export(name: &str) -> Option<Export> {
    EXPORTS.iter().copied().find(|entry| entry.name == name)
}

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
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
