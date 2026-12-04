pub const MODULE_NAME: &str = "x3daudio1_6.dll";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecOrdinal {
    /// The Wine spec uses `@`; the linker assigns the concrete PE ordinal.
    Automatic,
    Explicit(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    /// An implementation symbol in the DLL. This includes spec aliases.
    Implementation(&'static str),
    /// A PE forwarder string, conventionally `module.export`.
    Forwarder(&'static str),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// Ordinal notation in the Wine spec (`@` or an explicit ordinal).
    pub spec_ordinal: SpecOrdinal,
    /// Concrete ordinal observed in the Wine-built PE export table.
    pub pe_ordinal: u16,
    /// Implementation symbol or PE forwarder target from the spec.
    pub target: ExportTarget,
    pub calling_convention: &'static str,
    pub args: &'static [&'static str],
}

pub const EXPORTS: [ExportEntry; 2] = [
    ExportEntry {
        name: "X3DAudioCalculate",
        spec_ordinal: SpecOrdinal::Automatic,
        pe_ordinal: 1,
        target: ExportTarget::Implementation("X3DAudioCalculate"),
        calling_convention: "cdecl",
        args: &["ptr", "ptr", "ptr", "long", "ptr"],
    },
    ExportEntry {
        name: "X3DAudioInitialize",
        spec_ordinal: SpecOrdinal::Automatic,
        pe_ordinal: 2,
        target: ExportTarget::Implementation("LEGACY_X3DAudioInitialize"),
        calling_convention: "cdecl",
        args: &["long", "float", "ptr"],
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
