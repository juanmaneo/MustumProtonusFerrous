pub const MODULE_NAME: &str = "xapofx1_3.dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub ordinal: u16,
    pub calling_convention: &'static str,
    pub arg_count: usize,
    pub forwarder: Option<&'static str>,
}

// The spec omits explicit ordinals; winebuild assigns this sole export ordinal 1.
pub const EXPORTS: [ExportEntry; 1] = [ExportEntry {
    name: "CreateFX",
    ordinal: 1,
    calling_convention: "cdecl",
    arg_count: 2,
    forwarder: None,
}];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

pub fn find_by_ordinal(ordinal: u16) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}
