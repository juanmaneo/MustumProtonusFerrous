pub const MODULE_NAME: &str = "xapofx1_1.dll";

#[derive(Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub ordinal: u32,
    pub calling_convention: &'static str,
    pub arg_types: &'static [&'static str],
    pub arg_count: usize,
    pub forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 1] = [ExportEntry {
    name: "CreateFX",
    ordinal: 1,
    calling_convention: "cdecl",
    arg_types: &["ptr", "ptr"],
    arg_count: 2,
    forwarder: None,
}];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

pub fn find_by_ordinal(ordinal: u32) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}
