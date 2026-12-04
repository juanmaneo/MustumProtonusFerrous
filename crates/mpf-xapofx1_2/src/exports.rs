pub const MODULE_NAME: &str = "xapofx1_2.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub ordinal: u32,
    pub calling_convention: &'static str,
    pub arguments: &'static [&'static str],
    pub forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 1] = [ExportEntry {
    name: "CreateFX",
    ordinal: 1,
    calling_convention: "cdecl",
    arguments: &["ptr", "ptr"],
    forwarder: None,
}];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
