use crate::{wine_spec_unimplemented_stub, StubException, StubFunction, MODULE};

/// One line of `dlls/xpsprint/xpsprint.spec`, with the ordinal `winebuild` assigns to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecExport {
    pub ordinal: u16,
    /// `None` for a nameless `@` export, which is reached only by ordinal.
    pub name: Option<&'static str>,
}

/// The `xpsprint.spec` export table, in spec order. Every entry is `stub`.
pub const EXPORTS: [SpecExport; 5] = [
    SpecExport {
        ordinal: 3,
        name: None,
    },
    SpecExport {
        ordinal: 5,
        name: None,
    },
    SpecExport {
        ordinal: 4,
        name: Some("DllMain"),
    },
    SpecExport {
        ordinal: 6,
        name: Some("StartXpsPrintJob1"),
    },
    SpecExport {
        ordinal: 7,
        name: Some("StartXpsPrintJob"),
    },
];

/// Resolves a named export to the stub exception it raises.
///
/// Names are matched exactly, including case. Returns `None` when the spec does not export `name`,
/// including for nameless exports.
#[must_use]
pub fn resolve_export(name: &str) -> Option<StubException> {
    EXPORTS
        .iter()
        .find(|export| export.name == Some(name))
        .map(export_record)
}

/// Resolves an ordinal to the stub exception it raises.
///
/// Returns `None` when the spec assigns no export to `ordinal`.
#[must_use]
pub fn resolve_ordinal(ordinal: u16) -> Option<StubException> {
    EXPORTS
        .iter()
        .find(|export| export.ordinal == ordinal)
        .map(export_record)
}

fn export_record(export: &SpecExport) -> StubException {
    let function = match export.name {
        Some(name) => StubFunction::Name(name),
        None => StubFunction::Ordinal(export.ordinal),
    };
    wine_spec_unimplemented_stub(MODULE, function)
}
