pub const MODULE_NAME: &str = "x3daudio1_2.dll";

#[derive(Debug, PartialEq, Eq)]
pub struct ExportEntry {
    /// Ordinal assigned to this export in the built PE (the spec uses `@`).
    pub ordinal: u16,
    pub name: &'static str,
    pub calling_convention: &'static str,
    /// Wine spec architecture selector (`i386` or `!i386`).
    pub arch: &'static str,
    pub arg_count: usize,
    /// Implementation symbol named on the right-hand side of the Wine spec.
    pub implementation: &'static str,
    /// PE export forwarder string, if the built export is a forwarder.
    pub pe_forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        ordinal: 1,
        name: "_X3DAudioCalculate@20",
        calling_convention: "stdcall",
        arch: "i386",
        arg_count: 5,
        implementation: "LEGACY_X3DAudioCalculate",
        pe_forwarder: None,
    },
    ExportEntry {
        ordinal: 2,
        name: "_X3DAudioInitialize@12",
        calling_convention: "stdcall",
        arch: "i386",
        arg_count: 3,
        implementation: "LEGACY_X3DAudioInitialize",
        pe_forwarder: None,
    },
    ExportEntry {
        ordinal: 1,
        name: "X3DAudioCalculate",
        calling_convention: "stdcall",
        arch: "!i386",
        arg_count: 5,
        implementation: "LEGACY_X3DAudioCalculate",
        pe_forwarder: None,
    },
    ExportEntry {
        ordinal: 2,
        name: "X3DAudioInitialize",
        calling_convention: "stdcall",
        arch: "!i386",
        arg_count: 3,
        implementation: "LEGACY_X3DAudioInitialize",
        pe_forwarder: None,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
