pub const MODULE_NAME: &str = "x3daudio1_5.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// Effective PE ordinal, assigned by the spec entry order for `@` exports.
    pub ordinal: u16,
    /// Whether the ordinal was explicitly written in the Wine spec.
    pub ordinal_is_explicit: bool,
    /// Internal implementation symbol from the Wine spec alias, if any.
    pub target: &'static str,
    /// PE forwarder string. Spec aliases are implementation symbols, not PE forwarders.
    pub forwarder: Option<&'static str>,
    pub calling_convention: &'static str,
    pub args: &'static [&'static str],
}

pub const EXPORTS: [ExportEntry; 2] = [
    ExportEntry {
        name: "X3DAudioCalculate",
        ordinal: 1,
        ordinal_is_explicit: false,
        target: "X3DAudioCalculate",
        forwarder: None,
        calling_convention: "cdecl",
        args: &["ptr", "ptr", "ptr", "long", "ptr"],
    },
    ExportEntry {
        name: "X3DAudioInitialize",
        ordinal: 2,
        ordinal_is_explicit: false,
        target: "LEGACY_X3DAudioInitialize",
        forwarder: None,
        calling_convention: "cdecl",
        args: &["long", "float", "ptr"],
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
