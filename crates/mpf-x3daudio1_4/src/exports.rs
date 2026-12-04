pub const MODULE_NAME: &str = "x3daudio1_4.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// Ordinal assigned in the built PE image.
    pub ordinal: u16,
    /// Ordinal written explicitly in the Wine spec; `@` entries use `None`.
    pub explicit_ordinal: Option<u16>,
    /// Optional implementation-symbol alias written in the Wine spec.
    pub spec_target: Option<&'static str>,
    /// PE forwarder string; neither export is a forwarder.
    pub forwarder: Option<&'static str>,
    pub calling_convention: &'static str,
    pub args: &'static [&'static str],
}

pub const EXPORTS: [ExportEntry; 2] = [
    ExportEntry {
        name: "X3DAudioCalculate",
        ordinal: 1,
        explicit_ordinal: None,
        spec_target: None,
        forwarder: None,
        calling_convention: "cdecl",
        args: &["ptr", "ptr", "ptr", "long", "ptr"],
    },
    ExportEntry {
        name: "X3DAudioInitialize",
        ordinal: 2,
        explicit_ordinal: None,
        spec_target: Some("LEGACY_X3DAudioInitialize"),
        forwarder: None,
        calling_convention: "cdecl",
        args: &["long", "float", "ptr"],
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
