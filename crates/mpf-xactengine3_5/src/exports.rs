//! Export table from `dlls/xactengine3_5/xactengine3_5.spec`.

pub const MODULE_NAME: &str = "xactengine3_5.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub calling_convention: &'static str,
    pub arg_count: usize,
    pub private: bool,
}

pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        name: "DllCanUnloadNow",
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
    },
    ExportEntry {
        name: "DllGetClassObject",
        calling_convention: "stdcall",
        arg_count: 3,
        private: true,
    },
    ExportEntry {
        name: "DllRegisterServer",
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
    },
    ExportEntry {
        name: "DllUnregisterServer",
        calling_convention: "stdcall",
        arg_count: 0,
        private: true,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
