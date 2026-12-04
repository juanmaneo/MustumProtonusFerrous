pub const MODULE_NAME: &str = "x3daudio1_7.dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// Explicit ordinal from the spec; `None` represents a spec `@` entry.
    pub spec_ordinal: Option<u16>,
    /// Effective ordinal recorded in the built PE.
    pub ordinal: u16,
    /// Spec implementation symbol; this is not a PE forwarder string.
    pub target: &'static str,
    /// PE forwarder string, if the export is forwarded to another module.
    pub forwarder: Option<&'static str>,
    pub calling_convention: &'static str,
    pub args: &'static [&'static str],
}

/// Entries from `dlls/x3daudio1_7/x3daudio1_7.spec`, with ordinals observed in
/// Wine's built PE. The spec's `@` ordinals are assigned in declaration order.
pub const EXPORTS: [ExportEntry; 2] = [
    ExportEntry {
        name: "X3DAudioCalculate",
        spec_ordinal: None,
        ordinal: 1,
        target: "X3DAudioCalculate",
        forwarder: None,
        calling_convention: "cdecl",
        args: &["ptr", "ptr", "ptr", "long", "ptr"],
    },
    ExportEntry {
        name: "X3DAudioInitialize",
        spec_ordinal: None,
        ordinal: 2,
        target: "LEGACY_X3DAudioInitialize",
        forwarder: None,
        calling_convention: "cdecl",
        args: &["long", "float", "ptr"],
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
