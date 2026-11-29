pub const MODULE_NAME: &str = "x3daudio1_1.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub ordinal: Option<u16>,
    pub name: &'static str,
    pub calling_convention: &'static str,
    pub arch: Option<&'static str>,
    pub arg_count: usize,
    pub target: &'static str,
}

pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        ordinal: None,
        name: "_X3DAudioCalculate@20",
        calling_convention: "stdcall",
        arch: Some("i386"),
        arg_count: 5,
        target: "LEGACY_X3DAudioCalculate",
    },
    ExportEntry {
        ordinal: None,
        name: "_X3DAudioInitialize@12",
        calling_convention: "stdcall",
        arch: Some("i386"),
        arg_count: 3,
        target: "LEGACY_X3DAudioInitialize",
    },
    ExportEntry {
        ordinal: None,
        name: "X3DAudioCalculate",
        calling_convention: "stdcall",
        arch: Some("!i386"),
        arg_count: 5,
        target: "LEGACY_X3DAudioCalculate",
    },
    ExportEntry {
        ordinal: None,
        name: "X3DAudioInitialize",
        calling_convention: "stdcall",
        arch: Some("!i386"),
        arg_count: 3,
        target: "LEGACY_X3DAudioInitialize",
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
