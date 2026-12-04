pub const MODULE_NAME: &str = "x3daudio1_1.dll";

#[derive(Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub ordinal: u16,
    pub name: &'static str,
    pub calling_convention: &'static str,
    pub arch: Option<&'static str>,
    pub arg_count: usize,
    /// The implementation symbol named on the right side of the Wine spec line.
    pub target: &'static str,
    /// The PE forwarder string, if this export forwards through the export table.
    pub forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        ordinal: 1,
        name: "_X3DAudioCalculate@20",
        calling_convention: "stdcall",
        arch: Some("i386"),
        arg_count: 5,
        target: "LEGACY_X3DAudioCalculate",
        forwarder: None,
    },
    ExportEntry {
        ordinal: 2,
        name: "_X3DAudioInitialize@12",
        calling_convention: "stdcall",
        arch: Some("i386"),
        arg_count: 3,
        target: "LEGACY_X3DAudioInitialize",
        forwarder: None,
    },
    ExportEntry {
        ordinal: 1,
        name: "X3DAudioCalculate",
        calling_convention: "stdcall",
        arch: Some("!i386"),
        arg_count: 5,
        target: "LEGACY_X3DAudioCalculate",
        forwarder: None,
    },
    ExportEntry {
        ordinal: 2,
        name: "X3DAudioInitialize",
        calling_convention: "stdcall",
        arch: Some("!i386"),
        arg_count: 3,
        target: "LEGACY_X3DAudioInitialize",
        forwarder: None,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
