pub const MODULE_NAME: &str = "xactengine2_0.dll";

/// The spec leaves ordinals implicit; this base is recorded from the built PE export table.
pub const ORDINAL_BASE: u16 = 1;

#[derive(Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub ordinal: u16,
    pub calling_convention: &'static str,
    pub arg_count: usize,
    pub private: bool,
    pub forwarder: Option<&'static str>,
}

pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        name: "DllCanUnloadNow",
        ordinal: 1,
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
        forwarder: None,
    },
    ExportEntry {
        name: "DllGetClassObject",
        ordinal: 2,
        calling_convention: "stdcall",
        arg_count: 3,
        private: true,
        forwarder: None,
    },
    ExportEntry {
        name: "DllRegisterServer",
        ordinal: 3,
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
        forwarder: None,
    },
    ExportEntry {
        name: "DllUnregisterServer",
        ordinal: 4,
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
        forwarder: None,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
