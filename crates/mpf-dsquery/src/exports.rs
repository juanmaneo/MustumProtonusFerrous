//! The export inventory from Wine 11.22's `dlls/dsquery/dsquery.spec`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// Winebuild routes the entry to `__wine_spec_unimplemented_stub`.
    Stub,
    /// A body in `dlls/dsquery/main.c` is ported.
    Ported,
    /// Implemented by Wine runtime registration/unload glue, not by `main.c`.
    RuntimeWrapper,
}

/// An export row. `name: None` represents a spec entry written as `ordinal stub @`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: Option<u16>,
    pub name: Option<&'static str>,
    pub kind: ExportKind,
}

const fn named(name: &'static str, kind: ExportKind) -> Export {
    Export {
        ordinal: None,
        name: Some(name),
        kind,
    }
}

const fn ordinal(ordinal: u16) -> Export {
    Export {
        ordinal: Some(ordinal),
        name: None,
        kind: ExportKind::Stub,
    }
}

/// `dsquery.spec`, preserving source order and explicit ordinals.
pub const EXPORTS: [Export; 18] = [
    Export {
        ordinal: Some(256),
        name: Some("OpenSavedDsQuery"),
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: Some(257),
        name: Some("OpenSavedDsQueryW"),
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: Some(258),
        name: Some("OpenQueryWindow"),
        kind: ExportKind::Stub,
    },
    ordinal(512),
    ordinal(513),
    ordinal(514),
    ordinal(515),
    ordinal(516),
    ordinal(517),
    ordinal(518),
    ordinal(519),
    ordinal(520),
    ordinal(521),
    named("DllCanUnloadNow", ExportKind::RuntimeWrapper),
    named("DllGetClassObject", ExportKind::Ported),
    named("DllInstall", ExportKind::Stub),
    named("DllRegisterServer", ExportKind::RuntimeWrapper),
    named("DllUnregisterServer", ExportKind::RuntimeWrapper),
];

/// Look up a named spec export. Ordinal-only entries are not addressable by name.
pub fn export_by_name(name: &str) -> Option<Export> {
    EXPORTS
        .iter()
        .copied()
        .find(|entry| entry.name == Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_export_constructor_preserves_name_and_kind() {
        assert_eq!(
            named("TestExport", ExportKind::Ported),
            Export {
                ordinal: None,
                name: Some("TestExport"),
                kind: ExportKind::Ported,
            }
        );
    }

    #[test]
    fn ordinal_export_constructor_creates_an_unnamed_stub() {
        assert_eq!(
            ordinal(0x234),
            Export {
                ordinal: Some(0x234),
                name: None,
                kind: ExportKind::Stub,
            }
        );
    }
}
