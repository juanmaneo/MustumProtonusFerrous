pub const MODULE_NAME: &str = "x3daudio1_3.dll";

#[derive(Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// An ordinal written explicitly in the Wine spec; `@` leaves this unset.
    pub ordinal: Option<u16>,
    /// Ordinal assigned in the generated PE export directory.
    pub pe_ordinal: Option<u16>,
    pub calling_convention: &'static str,
    pub arch: Option<&'static str>,
    pub args: &'static [&'static str],
    /// Implementation symbol named by the Wine spec, not a PE forwarder.
    pub target: &'static str,
    /// PE forwarder string, if the export is forwarded to another module.
    pub forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 2] = [
    ExportEntry {
        name: "X3DAudioCalculate",
        ordinal: None,
        pe_ordinal: Some(1),
        calling_convention: "cdecl",
        arch: None,
        args: &["ptr", "ptr", "ptr", "long", "ptr"],
        target: "X3DAudioCalculate",
        forwarder: None,
    },
    ExportEntry {
        name: "X3DAudioInitialize",
        ordinal: None,
        pe_ordinal: Some(2),
        calling_convention: "cdecl",
        arch: None,
        args: &["long", "float", "ptr"],
        target: "LEGACY_X3DAudioInitialize",
        forwarder: None,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
