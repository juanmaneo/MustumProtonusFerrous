pub const MODULE_NAME: &str = "x3daudio1_4.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// Spec entries use `@`, so no explicit ordinal is assigned.
    pub ordinal: Option<u16>,
    /// Internal implementation symbol the export resolves to.
    pub target: &'static str,
    pub calling_convention: &'static str,
    pub args: &'static [&'static str],
}

pub const EXPORTS: [ExportEntry; 2] = [
    ExportEntry {
        name: "X3DAudioCalculate",
        ordinal: None,
        target: "X3DAudioCalculate",
        calling_convention: "cdecl",
        args: &["ptr", "ptr", "ptr", "long", "ptr"],
    },
    ExportEntry {
        name: "X3DAudioInitialize",
        ordinal: None,
        target: "LEGACY_X3DAudioInitialize",
        calling_convention: "cdecl",
        args: &["long", "float", "ptr"],
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
