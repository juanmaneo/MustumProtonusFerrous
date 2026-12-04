pub const MODULE_NAME: &str = "xapofx1_4.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub ordinal: u32,
    pub calling_convention: &'static str,
    pub arg_count: usize,
    pub argument_types: &'static [&'static str],
    pub forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 1] = [ExportEntry {
    name: "CreateFX",
    ordinal: 1,
    calling_convention: "cdecl",
    arg_count: 2,
    argument_types: &["ptr", "ptr"],
    forwarder: None,
}];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
