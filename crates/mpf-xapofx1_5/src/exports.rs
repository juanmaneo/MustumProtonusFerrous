pub const MODULE_NAME: &str = "xapofx1_5.dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    Code,
    Forwarder(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    /// Ordinal in the PE image; winebuild assigns one to the spec's `@` entry.
    pub ordinal: u32,
    pub calling_convention: &'static str,
    pub argument_types: &'static [&'static str],
    pub target: ExportTarget,
}

pub const EXPORTS: [ExportEntry; 1] = [ExportEntry {
    name: "CreateFX",
    ordinal: 1,
    calling_convention: "cdecl",
    argument_types: &["ptr", "ptr"],
    target: ExportTarget::Code,
}];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

pub fn find_by_ordinal(ordinal: u32) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}
