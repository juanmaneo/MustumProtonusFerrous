pub const MODULE_NAME: &str = "x3daudio1_0.dll";

/// One architecture-conditioned export from Wine's `x3daudio1_0.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    /// Ordinal observed in the built PE; the Wine spec assigns ordinals automatically with `@`.
    pub ordinal: u16,
    pub name: &'static str,
    pub calling_convention: &'static str,
    /// Wine spec architecture condition (`i386` or `!i386`).
    pub arch: &'static str,
    pub arg_count: usize,
    /// Wine spec link target, not a PE forwarder string.
    pub target: &'static str,
}

/// The four rows declared by the Wine spec. Each architecture emits its matching two rows.
pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        ordinal: 1,
        name: "_X3DAudioCalculate@20",
        calling_convention: "stdcall",
        arch: "i386",
        arg_count: 5,
        target: "LEGACY_X3DAudioCalculate",
    },
    ExportEntry {
        ordinal: 2,
        name: "_X3DAudioInitialize@12",
        calling_convention: "stdcall",
        arch: "i386",
        arg_count: 3,
        target: "LEGACY_X3DAudioInitialize",
    },
    ExportEntry {
        ordinal: 1,
        name: "X3DAudioCalculate",
        calling_convention: "stdcall",
        arch: "!i386",
        arg_count: 5,
        target: "LEGACY_X3DAudioCalculate",
    },
    ExportEntry {
        ordinal: 2,
        name: "X3DAudioInitialize",
        calling_convention: "stdcall",
        arch: "!i386",
        arg_count: 3,
        target: "LEGACY_X3DAudioInitialize",
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
