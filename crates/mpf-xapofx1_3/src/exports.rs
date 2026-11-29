pub const MODULE_NAME: &str = "xapofx1_3.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub calling_convention: &'static str,
    pub arg_count: usize,
}

pub const EXPORTS: [ExportEntry; 1] = [ExportEntry {
    name: "CreateFX",
    calling_convention: "cdecl",
    arg_count: 2,
}];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
