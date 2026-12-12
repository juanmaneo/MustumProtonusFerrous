//! Export table of Wine's `dlls/fntcache/fntcache.spec` checked against `main.c`.

/// The exports listed in `fntcache.spec`, in spec order.
pub const SPEC_EXPORTS: [&str; 3] = ["DllRegisterServer", "DllUnregisterServer", "ServiceMain"];

/// The complete runtime behavior represented by an export-table entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportBehavior {
    /// Wine's generated implementation for a spec export with no C body.
    GeneratedStub { return_value: u32 },
    /// Implemented in `main.c`.
    ServiceMain,
}

/// One export from `fntcache.spec`, including its runtime ordinal and visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecExport {
    pub ordinal: u16,
    pub name: &'static str,
    pub private: bool,
    pub behavior: ExportBehavior,
}

/// Wine 11.22's generated private stubs return zero when invoked.
pub const SPEC_EXPORT_TABLE: [SpecExport; 3] = [
    SpecExport {
        ordinal: 1,
        name: "DllRegisterServer",
        private: true,
        behavior: ExportBehavior::GeneratedStub { return_value: 0 },
    },
    SpecExport {
        ordinal: 2,
        name: "DllUnregisterServer",
        private: true,
        behavior: ExportBehavior::GeneratedStub { return_value: 0 },
    },
    SpecExport {
        ordinal: 3,
        name: "ServiceMain",
        private: true,
        behavior: ExportBehavior::ServiceMain,
    },
];

pub fn export_by_name(name: &str) -> Option<SpecExport> {
    SPEC_EXPORT_TABLE
        .iter()
        .copied()
        .find(|export| export.name == name)
}

pub fn export_by_ordinal(ordinal: u16) -> Option<SpecExport> {
    SPEC_EXPORT_TABLE
        .iter()
        .copied()
        .find(|export| export.ordinal == ordinal)
}

pub fn generated_stub_result(name: &str) -> Option<u32> {
    match export_by_name(name)?.behavior {
        ExportBehavior::GeneratedStub { return_value } => Some(return_value),
        ExportBehavior::ServiceMain => None,
    }
}

/// Whether `main.c` defines the export; spec-only exports are generated stubs.
pub fn defined_in_main_c(export: &str) -> bool {
    matches!(
        export_by_name(export).map(|entry| entry.behavior),
        Some(ExportBehavior::ServiceMain)
    )
}
